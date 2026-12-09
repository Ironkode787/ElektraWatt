// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The new IDs of a recorded session (doc 16 §3.11): what a session minted, kept in order, and the same IDs given
//! back to the session that replays it.
//!
//! The window names what a person made by its ID (a selection, most edits), so a replay of a person's session must
//! mint the IDs the session minted, in the same order. [`IdTape::source`] wraps a session's own source: every UUIDv7
//! minted through it is kept for [`IdTape::take_minted`]; while the tape holds IDs given to it ([`IdTape::give`]),
//! each mint takes the next of them whole (its time from the UUID's time bits and its 62 random bits), so
//! [`V7Generator`](crate::V7Generator) assembles that same UUID. A mint with none given is the inner source's, as
//! without a tape; [`IdTape::settle`] says how many given IDs were left and how many mints went beyond them. The
//! identity rules do not change (ADR-0004): a person's session mints from the system, recorded or not.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use uuid::Uuid;

use crate::v7::{EntropyError, IdSource, SystemSource, UnixTime, assemble};

/// The IDs minted through a session's sources and those given to them, shared: a clone is the same tape.
#[derive(Clone, Debug, Default)]
pub struct IdTape(Arc<Mutex<Reel>>);

#[derive(Debug, Default)]
struct Reel {
    /// The IDs minted since the last take, oldest first.
    minted: Vec<Uuid>,
    /// The IDs the next mints take, oldest first.
    given: VecDeque<Uuid>,
    /// The mints since the last settle that found no given ID.
    beyond: usize,
}

impl IdTape {
    /// An empty tape.
    pub fn new() -> IdTape {
        IdTape::default()
    }

    fn reel(&self) -> MutexGuard<'_, Reel> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The source of a session on this tape: `inner` (the system's without one) for the mints no given ID covers.
    pub fn source(&self, inner: Option<Box<dyn IdSource + Send>>) -> Box<dyn IdSource + Send> {
        Box::new(Taped {
            inner: inner.unwrap_or_else(|| Box::new(SystemSource)),
            tape: self.clone(),
            taking: None,
            time: UnixTime::default(),
        })
    }

    /// The IDs minted since the last call, oldest first.
    pub fn take_minted(&self) -> Vec<Uuid> {
        std::mem::take(&mut self.reel().minted)
    }

    /// Gives `ids` to the next mints, in order, after the IDs given before and not yet taken.
    pub fn give(&self, ids: impl IntoIterator<Item = Uuid>) {
        self.reel().given.extend(ids);
    }

    /// Ends a step of a replay: how many given IDs no mint took and how many mints found none since the last call.
    /// The given IDs left and the IDs minted are dropped.
    pub fn settle(&self) -> (usize, usize) {
        let mut reel = self.reel();
        let left = reel.given.len();
        reel.given.clear();
        reel.minted.clear();
        (left, std::mem::take(&mut reel.beyond))
    }
}

/// A session's source on an [`IdTape`]. A UUIDv7 is minted by one `now` and one `fill` of 8 bytes
/// ([`V7Generator::try_next`](crate::V7Generator::try_next)); `now` takes the next given ID, `fill` completes it.
struct Taped {
    inner: Box<dyn IdSource + Send>,
    tape: IdTape,
    /// The given ID the mint under way takes.
    taking: Option<Uuid>,
    /// The time the mint under way was given.
    time: UnixTime,
}

impl IdSource for Taped {
    fn now(&mut self) -> UnixTime {
        let given = self.tape.reel().given.pop_front();
        self.taking = given;
        self.time = match given {
            Some(id) => time_of(id),
            None => {
                self.tape.reel().beyond += 1;
                self.inner.now()
            }
        };
        self.time
    }

    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        let random = match self.taking.take() {
            Some(id) if buf.len() == 8 => {
                buf.copy_from_slice(&id.as_bytes()[8..]);
                Some(id)
            }
            _ => {
                self.inner.fill(buf)?;
                <[u8; 8]>::try_from(&*buf)
                    .ok()
                    .map(|random| assemble(self.time, random))
            }
        };
        if let Some(id) = random {
            self.tape.reel().minted.push(id);
        }
        Ok(())
    }
}

/// The time a UUIDv7 was minted at: its 48 bits of milliseconds and, from its 12 bits of `rand_a`, the fewest
/// nanoseconds that give those bits back.
fn time_of(id: Uuid) -> UnixTime {
    let b = id.as_bytes();
    let millis = b[..6].iter().fold(0u64, |m, &x| (m << 8) | u64::from(x));
    let fraction = (u32::from(b[6] & 0x0f) << 8) | u32::from(b[7]);
    UnixTime {
        millis,
        sub_ms_nanos: (fraction * 1_000_000).div_ceil(4096),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Id, V7Generator};

    /// A source that fails the test when a mint reaches it.
    struct Unused;

    impl IdSource for Unused {
        fn now(&mut self) -> UnixTime {
            panic!("a given ID was expected")
        }

        fn fill(&mut self, _: &mut [u8]) -> Result<(), EntropyError> {
            panic!("a given ID was expected")
        }
    }

    /// Lends a session's source to a generator, as the engine does.
    struct ByRef<'s>(&'s mut (dyn IdSource + Send));

    impl IdSource for ByRef<'_> {
        fn now(&mut self) -> UnixTime {
            self.0.now()
        }

        fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
            self.0.fill(buf)
        }
    }

    fn mint(source: &mut Box<dyn IdSource + Send>) -> Uuid {
        V7Generator::new(ByRef(source.as_mut())).next::<()>().as_uuid()
    }

    /// The IDs a session minted from the system, given back to a replay's session, come out the same, in the same
    /// order, without the replay's own source; the tape keeps them as minted.
    #[test]
    fn given_ids_are_minted_again_as_they_were() {
        let recorded = IdTape::new();
        let mut source = recorded.source(None);
        let mut ids: Vec<Uuid> = (0..64).map(|_| mint(&mut source)).collect();
        // The ends of the sub-millisecond fraction, which the time of a given ID must give back exactly.
        for (millis, sub_ms_nanos) in [(0, 0), (1_767_225_600_123, 999_999), ((1 << 48) - 1, 244)] {
            let mut at = V7Generator::new(Fixed(UnixTime { millis, sub_ms_nanos }));
            ids.push(at.next::<()>().as_uuid());
        }
        assert_eq!(recorded.take_minted(), ids[..64]);
        let replay = IdTape::new();
        let mut source = replay.source(Some(Box::new(Unused)));
        replay.give(ids.iter().copied());
        let again: Vec<Uuid> = ids.iter().map(|_| mint(&mut source)).collect();
        assert_eq!(again, ids);
        assert_eq!(replay.take_minted(), ids);
        assert_eq!(replay.settle(), (0, 0));
    }

    /// A replay that mints beyond the given IDs mints from its own source, and one that mints fewer leaves some:
    /// `settle` counts both and starts again at none.
    #[test]
    fn settle_counts_the_ids_left_and_the_mints_beyond_them() {
        let tape = IdTape::new();
        let mut source = tape.source(None);
        let given: Id<()> = Id::new_v7();
        tape.give([given.as_uuid()]);
        assert_eq!(mint(&mut source), given.as_uuid());
        let fresh = mint(&mut source);
        assert_ne!(fresh, given.as_uuid());
        assert_eq!(tape.settle(), (0, 1));
        tape.give([Id::<()>::new_v7().as_uuid(), Id::<()>::new_v7().as_uuid()]);
        mint(&mut source);
        assert_eq!(tape.settle(), (1, 0));
        assert_eq!(tape.settle(), (0, 0));
        assert!(tape.take_minted().is_empty(), "a settle drops what was minted");
    }

    /// A clock that stands at one time, with the system's entropy.
    struct Fixed(UnixTime);

    impl IdSource for Fixed {
        fn now(&mut self) -> UnixTime {
            self.0
        }

        fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
            SystemSource.fill(buf)
        }
    }
}
