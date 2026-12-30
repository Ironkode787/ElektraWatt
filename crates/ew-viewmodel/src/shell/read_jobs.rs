// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Imports whose reading runs as a job (doc 16 §8.3): an EDZ or a parts XML read for File ▸ Import…, a PLC
//! exchange file read and merged for its preview, a report spreadsheet made into a project. What needs no session (the
//! file read, parsed and, where the session's part of it was taken first, merged) runs on the job's thread and hands
//! back the rest of the import ([`Finish`]), which runs on the window's thread when the job ends: the dialog, the card
//! or the new project. Meanwhile the Jobs pane shows the read with Cancel, which takes effect when the parsing ends
//! (the job's checkpoint). A job of a project that closed meanwhile ends in nothing imported. A script and a headless
//! run wait for the read, so their outcome is the finish's; in the window a failed end shows in the banner.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ew_api::ew_jobs::{Job, JobCtl, JobEnd, JobError, JobOptions};

use super::said::Banner;
use super::whole::Whole;
use super::{Outcome, failed};
use crate::jobs::JobKind;
use crate::key;
use crate::shell::Frame;
use crate::strings;

/// The rest of an import, run on the window's thread when its read ends, on the shell as the whole sees it (ADR-0035
/// amendment 5): an area's end is written with `Area::later`, which hands it the area's lens.
pub(crate) type Finish = Box<dyn FnOnce(&mut Whole) -> Outcome + Send>;

/// A read running as a job, and what its end needs.
pub(crate) struct ReadJob {
    job: Job<Finish>,
    after: AfterRead,
}

/// What a read's end needs: its entry in the Jobs pane, the project session it was started in (`None`: none was
/// open) and the file's name.
struct AfterRead {
    number: u64,
    epoch: Option<u64>,
    name: String,
}

impl std::fmt::Debug for ReadJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadJob")
            .field("number", &self.after.number)
            .finish_non_exhaustive()
    }
}

impl Whole {
    /// Runs `read` (the file `name` read and parsed off the window's thread) as a job of the Jobs pane; its end runs
    /// the [`Finish`] it hands back (see the module documentation). A script and a headless run wait for it. `read` is
    /// handed the job's checkpoint, which an entry's Cancel fails, to ask between the parts of its work.
    pub(crate) fn start_read(
        &mut self,
        name: &str,
        read: impl FnOnce(&dyn Fn(&'static str) -> Result<(), JobError>) -> Result<Finish, JobError>
        + Send
        + 'static,
    ) -> Outcome {
        let options = JobOptions {
            name: JobKind::Read.word().to_owned(),
            waker: self.jobs.waker.clone(),
            gate: self.jobs.hooks.gate(),
        };
        let hooks = self.jobs.hooks.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let body = {
            // The entry's Cancel, read at each checkpoint (the Jobs pane sets it; the job's own flag is a script's).
            let cancel = Arc::clone(&cancel);
            move |ctl: &JobCtl| {
                let stop = |at: &'static str| -> Result<(), JobError> {
                    ctl.checkpoint(at)?;
                    if cancel.load(Ordering::Relaxed) {
                        return Err(JobError::Cancelled);
                    }
                    Ok(())
                };
                // A test fault (a debug build only): the body panics, as a reader's panic would end it.
                hooks.fault("read");
                stop("read")?;
                let finish = read(&stop)?;
                stop("parsed")?;
                Ok(finish)
            }
        };
        let Ok(job) = Job::spawn(options, body) else {
            return failed(key!("error-import-read"), &[name]);
        };
        let (rev, epoch) = self
            .project
            .as_ref()
            .map_or((0, None), |p| (p.session.world().rev.0, Some(p.epoch)));
        let number = self.jobs.start_flagged(
            JobKind::Read,
            name.to_owned(),
            rev,
            epoch.unwrap_or_default(),
            cancel,
        );
        let after = AfterRead {
            number,
            epoch,
            name: name.to_owned(),
        };
        if self.mode == super::Mode::Headless || !self.is_person() {
            return self.finish_read(job.wait(), after);
        }
        self.import.reads.push(ReadJob { job, after });
        Outcome::Done
    }

    /// Takes the ends of the reads that have finished (the window every frame, through `poll_jobs`).
    pub(super) fn poll_reads(&mut self) {
        let mut i = 0;
        while i < self.import.reads.len() {
            match self.import.reads[i].job.try_end() {
                Some(end) => {
                    let pending = self.import.reads.remove(i);
                    let outcome = self.finish_read(end, pending.after);
                    self.say_failed_end(outcome);
                }
                None => i += 1,
            }
        }
    }

    /// Waits for the running reads and takes their ends (the end of a headless run).
    pub(super) fn wait_reads(&mut self) {
        for ReadJob { job, after } in std::mem::take(&mut self.import.reads) {
            let outcome = self.finish_read(job.wait(), after);
            self.say_failed_end(outcome);
        }
    }
}

impl Frame {
    /// A job's failed end said as an action's failure is, in the banner: no caller takes the outcome of an end that
    /// comes later. A cancel says itself in its toast.
    pub(super) fn say_failed_end(&mut self, outcome: Outcome) {
        if let Outcome::Failed { message } = outcome
            && self.toast().is_none_or(|t| t.text != message)
        {
            self.banner = Some(Banner::failed(message));
        }
    }
}

impl Whole {
    /// The end of a read: its entry leaves the Jobs pane; a cancel or a panic is said in words; else the rest of the
    /// import runs, unless another project was opened or the project closed meanwhile, which is said too.
    fn finish_read(&mut self, end: JobEnd<Finish>, pending: AfterRead) -> Outcome {
        self.jobs.entries.retain(|e| e.number != pending.number);
        if self.project.as_ref().map(|p| p.epoch) != pending.epoch {
            return failed(key!("error-import-dropped"), &[&pending.name]);
        }
        match end {
            JobEnd::Done(finish) => {
                let outcome = finish(self);
                self.count_set();
                outcome
            }
            JobEnd::Cancelled => {
                let message = strings::format(key!("error-import-cancelled"), &[&pending.name]);
                self.notify(message.clone(), false);
                Outcome::Failed { message }
            }
            // The stop of an importer, in its one set of words.
            JobEnd::Panicked | JobEnd::Failed(_) => Outcome::Failed {
                message: ew_api::import::Said::said(
                    &ew_api::import::Refusal::Panicked {
                        file: pending.name.clone(),
                    },
                    strings::rule_language(),
                ),
            },
        }
    }
}

/// The bytes of a file an importer reads, `None` when it is larger than the importers' input limit (never more than
/// one byte past the limit is read).
pub(in crate::shell) fn read_limited(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read;
    let limit = ew_api::import::Limits::default().max_input_bytes;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}
