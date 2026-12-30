// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded EDZ archive reading. No archive path is ever used as a filesystem path.

use std::collections::BTreeSet;
use std::io::{Cursor, Read};

use ew_interop_api::ew_schema::{AssetFormat, document_magic};
use ew_interop_api::{ArchiveNameWhy, Datum, ImportError, RefuseSay};

use crate::seven::{MAX_COUNT, RATIO};
use crate::{
    MAX_EDZ, MAX_EDZ_UNPACKED, MAX_FILE, MAX_INPUT, MAX_TOTAL, OVER_EDZ, OVER_EDZ_UNPACKED, OVER_ENTRIES,
    OVER_INPUT, OVER_MEMBER, OVER_RATIO, OVER_TOTAL, ReadError,
};

/// A bound of a read and the key of its refusal ([`crate::limit_of`]).
#[derive(Clone, Copy)]
pub(crate) struct Bound {
    pub(crate) most: u64,
    pub(crate) key: &'static str,
}

/// What a read of an archive takes: the archive itself, its members unpacked in all, and whether the members that are
/// documents by their content (PDF, PNG, JPEG) are read, each within the limit of its format. With documents a ZIP
/// counts into the total only what is read.
#[derive(Clone, Copy)]
pub(crate) struct Caps {
    pub(crate) archive: Bound,
    pub(crate) unpacked: Bound,
    pub(crate) documents: bool,
}

/// The read of a symbol import.
pub(crate) const SYMBOL_CAPS: Caps = Caps {
    archive: Bound {
        most: MAX_INPUT,
        key: OVER_INPUT,
    },
    unpacked: Bound {
        most: MAX_TOTAL,
        key: OVER_TOTAL,
    },
    documents: false,
};

/// The read of a parts import (doc 07 §3.6).
pub(crate) const PART_CAPS: Caps = Caps {
    archive: Bound {
        most: MAX_EDZ,
        key: OVER_EDZ,
    },
    unpacked: Bound {
        most: MAX_EDZ_UNPACKED,
        key: OVER_EDZ_UNPACKED,
    },
    documents: true,
};

/// The most bytes that tell a document by its first ones.
const HEAD: u64 = 8;

/// The name of a member with `/` for its separator, or the refusal that names it and why it is no path the reader takes.
pub(crate) fn safe_name(name: &str) -> Result<String, ReadError> {
    use ArchiveNameWhy as W;
    let name = name.replace('\\', "/");
    let segments = || name.split('/');
    let why = if name.is_empty() {
        W::Empty
    } else if name.len() > 1024 {
        W::TooLong
    } else if name.chars().any(char::is_control) {
        W::Control
    } else if name.contains(':') {
        W::Colon
    } else if name.starts_with('/') {
        W::Absolute
    } else if segments().any(|p| p == "..") {
        W::ParentSegment
    } else if segments().any(|p| p.is_empty() || p == ".") {
        W::EmptySegment
    } else {
        return Ok(name);
    };
    Err(entry_refused(RefuseSay::EplanArchiveEntryName {
        name_why: why,
        name: entry(&name),
    }))
}

/// The refusal of an archive that holds the member `name` twice (ignoring ASCII case).
fn twice(name: &str) -> ReadError {
    entry_refused(RefuseSay::EplanArchiveEntryTwice { name: entry(name) })
}

fn entry(name: &str) -> Datum {
    Datum::from_file(name.escape_debug().to_string())
}

fn entry_refused(say: RefuseSay) -> ReadError {
    ReadError::Refused(ImportError::malformed(say, None))
}

/// What a read of an archive gives: the members kept by their names and the documents by their content (name and
/// bytes), the documents above the limit of their format (name, format and size), and the names of those left unread.
#[derive(Default)]
pub(crate) struct Members {
    pub(crate) files: Vec<(String, Vec<u8>)>,
    pub(crate) documents: Vec<(String, Vec<u8>)>,
    pub(crate) too_large: Vec<(String, AssetFormat, u64)>,
    pub(crate) skipped: Vec<String>,
}

pub(crate) fn read(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, ReadError> {
    read_matching(bytes, SYMBOL_CAPS, &|_, _| true).map(|m| m.files)
}

/// The members `keep` names by name and size, the documents where `caps` reads them, and the names of the others, which
/// are counted into the ratio but never opened (but for their first bytes, which tell a document): a member above
/// [`MAX_FILE`] that nobody reads (a 3D model) does not refuse the archive.
pub(crate) fn read_matching(
    bytes: &[u8],
    caps: Caps,
    keep: &dyn Fn(&str, u64) -> bool,
) -> Result<Members, ReadError> {
    if bytes.len() as u64 > caps.archive.most {
        return Err(caps.archive.key.into());
    }
    if bytes.starts_with(b"PK") {
        return zip(bytes, caps, keep);
    }
    use sevenz_rust2::{ArchiveReader, Password};
    crate::seven::check(bytes, caps.unpacked)?;
    let mut reader = ArchiveReader::new(Cursor::new(bytes), Password::empty())
        .map_err(|_| "eplan-archive-invalid".to_owned())?;
    reader.set_thread_count(1);
    let mut decoded = 0u64;
    for block in &reader.archive().blocks {
        let most = caps.unpacked.most;
        decoded = decoded
            .checked_add(block.get_unpack_size())
            .ok_or(caps.unpacked.key)?;
        if decoded > most
            || block
                .coders
                .iter()
                .any(|c| block.get_unpack_size_for_coder(c) > most)
        {
            return Err(caps.unpacked.key.into());
        }
    }
    let mut total = 0u64;
    let mut names = BTreeSet::new();
    for file in &reader.archive().files {
        if file.is_directory {
            let check = file
                .name
                .strip_suffix(['/', '\\'])
                .filter(|s| !s.is_empty())
                .unwrap_or(&file.name);
            safe_name(check)?;
            continue;
        }
        let name = safe_name(&file.name)?;
        // A deletion marker of an updated archive is no member this reader reads.
        if file.is_anti_item {
            return Err("eplan-archive-invalid".into());
        }
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(twice(&name));
        }
        total = total.checked_add(file.size).ok_or(caps.unpacked.key)?;
        if file.size > MAX_FILE && keep(&name, file.size) {
            return Err(OVER_MEMBER.into());
        }
        if total > caps.unpacked.most {
            return Err(caps.unpacked.key.into());
        }
    }
    if total > (bytes.len() as u64).saturating_mul(RATIO) {
        return Err(OVER_RATIO.into());
    }
    let mut out = Members::default();
    reader
        .for_each_entries(|entry, stream| {
            if entry.is_directory {
                return Ok(true);
            }
            let name = entry.name.replace('\\', "/");
            let mut data = Vec::new();
            if caps.documents {
                Read::take(&mut *stream, HEAD).read_to_end(&mut data)?;
            }
            // A member is what its first bytes say it is; a name makes a document of nothing.
            let document = document_magic(&data);
            let most = match document {
                Some(format) if entry.size > format.max_bytes() as u64 => {
                    out.too_large.push((name, format, entry.size));
                    return Ok(true);
                }
                Some(format) => format.max_bytes() as u64,
                None if keep(&name, entry.size) => MAX_FILE,
                None => {
                    out.skipped.push(name);
                    return Ok(true);
                }
            };
            // The bytes are counted, whatever the header said.
            Read::take(&mut *stream, (most + 1).saturating_sub(data.len() as u64)).read_to_end(&mut data)?;
            if data.len() as u64 != entry.size || data.len() as u64 > most {
                return Err(sevenz_rust2::Error::Other("entry size mismatch".into()));
            }
            match document {
                Some(_) => out.documents.push((name, data)),
                None => out.files.push((name, data)),
            }
            Ok(true)
        })
        .map_err(|_| "eplan-archive-invalid".to_owned())?;
    Ok(out)
}

/// The first bytes of a ZIP member's `data`: a stored one's own, a deflated one's by unpacking that many.
fn head(data: &[u8], method: usize) -> Vec<u8> {
    if method == 0 {
        return data[..data.len().min(HEAD as usize)].to_vec();
    }
    match miniz_oxide::inflate::decompress_to_vec_with_limit(data, HEAD as usize) {
        Ok(head) => head,
        Err(e) if e.status == miniz_oxide::inflate::TINFLStatus::HasMoreOutput => e.output,
        Err(_) => Vec::new(),
    }
}

fn u16_at(b: &[u8], at: usize) -> Result<usize, String> {
    Ok(u16::from_le_bytes(
        b.get(at..at + 2)
            .ok_or("eplan-archive-invalid")?
            .try_into()
            .map_err(|_| "eplan-archive-invalid")?,
    ) as usize)
}
fn u32_at(b: &[u8], at: usize) -> Result<usize, String> {
    Ok(u32::from_le_bytes(
        b.get(at..at + 4)
            .ok_or("eplan-archive-invalid")?
            .try_into()
            .map_err(|_| "eplan-archive-invalid")?,
    ) as usize)
}

/// Stored and raw-deflate ZIP, including ordinary comments and data descriptors. ZIP64/encryption refused.
fn zip(b: &[u8], caps: Caps, keep: &dyn Fn(&str, u64) -> bool) -> Result<Members, ReadError> {
    let end = (b.len().saturating_sub(65557)..b.len().saturating_sub(21))
        .rev()
        .find(|&i| {
            b.get(i..i + 4) == Some(b"PK\x05\x06")
                && u16_at(b, i + 20).ok().is_some_and(|n| i + 22 + n == b.len())
        })
        .ok_or("eplan-archive-invalid")?;
    let count = u16_at(b, end + 10)?;
    if count as u64 > MAX_COUNT {
        return Err(OVER_ENTRIES.into());
    }
    // A split archive (its disk numbers) or a count that differs from its disk's: not an archive this reader reads.
    if u16_at(b, end + 4)? != 0 || u16_at(b, end + 6)? != 0 || u16_at(b, end + 8)? != count {
        return Err("eplan-archive-invalid".into());
    }
    let start = u32_at(b, end + 16)?;
    if start.checked_add(u32_at(b, end + 12)?) != Some(end) {
        return Err("eplan-archive-invalid".into());
    }
    let mut at = start;
    let mut total = 0u64;
    let mut names = BTreeSet::new();
    let mut out = Members::default();
    let mut ranges = Vec::new();
    for _ in 0..count {
        if b.get(at..at + 4) != Some(b"PK\x01\x02") {
            return Err("eplan-archive-invalid".into());
        }
        let flags = u16_at(b, at + 8)?;
        let method = u16_at(b, at + 10)?;
        let crc = u32_at(b, at + 16)? as u32;
        let compressed = u32_at(b, at + 20)?;
        let size = u32_at(b, at + 24)?;
        let len = u16_at(b, at + 28)?;
        let extra = u16_at(b, at + 30)?;
        let comment = u16_at(b, at + 32)?;
        let local = u32_at(b, at + 42)?;
        let name = std::str::from_utf8(b.get(at + 46..at + 46 + len).ok_or("eplan-archive-invalid")?)
            .map_err(|_| "eplan-archive-invalid")?;
        at = at
            .checked_add(46 + len + extra + comment)
            .filter(|v| *v <= end)
            .ok_or("eplan-archive-invalid")?;
        if flags & (1 | 64) != 0 || !matches!(method, 0 | 8) {
            return Err("eplan-archive-method".into());
        }
        if (name.ends_with('/') || name.ends_with('\\')) && size == 0 && compressed == 0 {
            let check = name
                .strip_suffix(['/', '\\'])
                .filter(|s| !s.is_empty())
                .unwrap_or(name);
            safe_name(check)?;
            continue;
        }
        let name = safe_name(name)?;
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(twice(&name));
        }
        let wanted = keep(&name, size as u64);
        if size as u64 > MAX_FILE && wanted {
            return Err(OVER_MEMBER.into());
        }
        // A read without documents counts every member; one with them counts what it reads, below.
        if !caps.documents {
            total = total.checked_add(size as u64).ok_or(caps.unpacked.key)?;
            if total > caps.unpacked.most {
                return Err(caps.unpacked.key.into());
            }
        }
        if size as u64 > (compressed as u64).saturating_mul(RATIO).max(1024) {
            return Err(OVER_RATIO.into());
        }
        if method == 0 && compressed != size {
            return Err("eplan-archive-invalid".into());
        }
        if b.get(local..local + 4) != Some(b"PK\x03\x04")
            || u16_at(b, local + 6)? != flags
            || u16_at(b, local + 8)? != method
        {
            return Err("eplan-archive-invalid".into());
        }
        let local_len = u16_at(b, local + 26)?;
        let local_extra = u16_at(b, local + 28)?;
        let local_name = std::str::from_utf8(
            b.get(local + 30..local + 30 + local_len)
                .ok_or("eplan-archive-invalid")?,
        )
        .map_err(|_| "eplan-archive-invalid")?;
        if safe_name(local_name)? != name {
            return Err("eplan-archive-invalid".into());
        }
        let data_start = local
            .checked_add(30 + local_len + local_extra)
            .ok_or("eplan-archive-invalid")?;
        let data_end = data_start
            .checked_add(compressed)
            .filter(|v| *v <= start)
            .ok_or("eplan-archive-invalid")?;
        if ranges.iter().any(|&(a, z)| local < z && data_end > a) {
            return Err("eplan-archive-invalid".into());
        }
        ranges.push((local, data_end));
        let data = b.get(data_start..data_end).ok_or("eplan-archive-invalid")?;
        let first = if caps.documents {
            head(data, method)
        } else {
            Vec::new()
        };
        let document = document_magic(&first);
        match document {
            Some(format) if size > format.max_bytes() => {
                out.too_large.push((name, format, size as u64));
                continue;
            }
            None if !wanted => {
                out.skipped.push(name);
                continue;
            }
            _ => {}
        }
        if caps.documents {
            total = total.checked_add(size as u64).ok_or(caps.unpacked.key)?;
            if total > caps.unpacked.most {
                return Err(caps.unpacked.key.into());
            }
        }
        // The bytes are counted, whatever the header says: a stored member is its size, a deflated one stops at it.
        let data = if method == 0 {
            if data.len() != size {
                return Err("eplan-archive-invalid".into());
            }
            data.to_vec()
        } else {
            miniz_oxide::inflate::decompress_to_vec_with_limit(data, size)
                .map_err(|_| "eplan-archive-invalid")?
        };
        if data.len() != size || crc32fast::hash(&data) != crc {
            return Err("eplan-archive-invalid".into());
        }
        match document {
            Some(_) => out.documents.push((name, data)),
            None => out.files.push((name, data)),
        }
    }
    if at != end {
        return Err("eplan-archive-invalid".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ZIP of stored `members`.
    fn zip_of(members: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut central) = (Vec::new(), Vec::new());
        for (name, data) in members {
            // Version, flags, method, time and date; then the CRC, both sizes and the lengths of name and extra.
            let mut head = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            head.extend(crc32fast::hash(data).to_le_bytes());
            head.extend((data.len() as u32).to_le_bytes().repeat(2));
            head.extend((name.len() as u16).to_le_bytes());
            head.extend([0, 0]);
            central.extend(b"PK\x01\x02\x14\0");
            central.extend(&head);
            // Comment, disk and attributes; then the place of the local header.
            central.extend([0; 10]);
            central.extend((out.len() as u32).to_le_bytes());
            central.extend(name.as_bytes());
            out.extend(b"PK\x03\x04");
            out.extend(&head);
            out.extend(name.as_bytes());
            out.extend(*data);
        }
        let (start, size) = (out.len() as u32, central.len() as u32);
        out.extend(central);
        out.extend(b"PK\x05\x06\0\0\0\0");
        out.extend((members.len() as u16).to_le_bytes().repeat(2));
        out.extend(size.to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    /// A ZIP counts into the total what it reads and stops before it takes the memory of the member that passes the
    /// bound; what it does not read is not counted.
    #[test]
    fn a_zip_counts_what_it_reads_against_the_bound() {
        let pdf = [b"%PDF-".as_slice(), &[b'x'; 95]].concat();
        let other = [b'y'; 1000];
        let zip = zip_of(&[("a.pdf", &pdf), ("b.pdf", &pdf), ("c.dwg", &other)]);
        let to = |most| Caps {
            unpacked: Bound {
                most,
                key: OVER_EDZ_UNPACKED,
            },
            ..PART_CAPS
        };
        let Ok(read) = read_matching(&zip, to(200), &|_, _| false) else {
            panic!("not read")
        };
        assert_eq!(
            (read.documents.len(), read.skipped.as_slice()),
            (2, &["c.dwg".to_owned()][..])
        );
        let refused = read_matching(&zip, to(199), &|_, _| false).err();
        assert!(matches!(refused, Some(ReadError::Key(key)) if key == OVER_EDZ_UNPACKED));
    }
}
