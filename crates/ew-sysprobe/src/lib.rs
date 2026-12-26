// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Process liveness and start time on the host operating system (doc 04 §3.6, doc 18 §11.2).
//!
//! `ew-store` keeps `#![forbid(unsafe_code)]` and calls [`probe`] through `OsProbe`. On Linux this crate uses
//! `/proc` without `unsafe`; on Windows it calls the process-query Win32 functions through `windows-sys`; on
//! other operating systems it reports [`ProcessState::Unknown`].

#![cfg_attr(not(windows), forbid(unsafe_code))]
#![deny(missing_docs)]

use std::time::SystemTime;

/// What the operating system reports about a process on this host.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProcessState {
    /// Running, with its start time where the platform reports one.
    Alive {
        /// The process creation time, if known.
        started: Option<SystemTime>,
    },
    /// Not running.
    Dead,
    /// The platform or permissions gave no answer.
    Unknown,
}

/// Reports whether process `pid` is running on this host and, where available, when it started.
pub fn probe(pid: u32) -> ProcessState {
    platform::probe(pid)
}

#[cfg(target_os = "linux")]
mod platform {
    use std::io;
    use std::time::{Duration, UNIX_EPOCH};

    use super::ProcessState;

    /// Linux exports `/proc/<pid>/stat` field 22 in hundredths of a second (`USER_HZ = 100`).
    const TICKS_PER_SEC: u64 = 100;
    const NANOS_PER_TICK: u64 = 10_000_000;

    pub(super) fn probe(pid: u32) -> ProcessState {
        let stat = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound || e.raw_os_error() == Some(3) => {
                return ProcessState::Dead;
            }
            Err(_) => return ProcessState::Unknown,
        };
        // Field 2 is `(<comm>)` and may contain spaces or parentheses, so split after the last `)`.
        let Some((_, rest)) = stat.rsplit_once(')') else {
            return ProcessState::Unknown;
        };
        let mut fields = rest.split_whitespace();
        // Field 3 is the state: `Z` is a killed process not yet collected by its parent, `X`/`x` is dead.
        let Some(state) = fields.next() else {
            return ProcessState::Unknown;
        };
        if matches!(state, "Z" | "X" | "x") {
            return ProcessState::Dead;
        }
        // Field 22 (`starttime`) is 19 tokens after field 3 (already consumed 1 of 20).
        let started = fields
            .nth(18)
            .and_then(|s| s.parse::<u64>().ok())
            .and_then(|ticks| {
                let btime = boot_time()?;
                let secs = btime.checked_add(ticks / TICKS_PER_SEC)?;
                let nanos = u32::try_from((ticks % TICKS_PER_SEC) * NANOS_PER_TICK).ok()?;
                Some(UNIX_EPOCH + Duration::new(secs, nanos))
            });
        ProcessState::Alive { started }
    }

    fn boot_time() -> Option<u64> {
        let stat = std::fs::read_to_string("/proc/stat").ok()?;
        stat.lines()
            .find_map(|line| line.strip_prefix("btime "))
            .and_then(|s| s.trim().parse::<u64>().ok())
    }
}

#[cfg(windows)]
mod platform {
    use std::time::{Duration, UNIX_EPOCH};

    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, FILETIME, GetLastError, HANDLE, STATUS_PENDING,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    use super::ProcessState;

    /// `STILL_ACTIVE` (0x103), identical to `STATUS_PENDING`.
    const STILL_ACTIVE: u32 = STATUS_PENDING as u32;
    /// 100-nanosecond intervals between 1601-01-01T00:00:00Z (Windows FILETIME epoch) and 1970-01-01T00:00:00Z.
    const FILETIME_UNIX_EPOCH_DIFF: u64 = 116_444_736_000_000_000;

    struct OwnedHandle(HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            // SAFETY: `self.0` is a valid non-null process handle returned by `OpenProcess` and owned solely by
            // `self`; `Drop` closes it once.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    pub(super) fn probe(pid: u32) -> ProcessState {
        // SAFETY: `OpenProcess` is a thread-safe Win32 call taking plain integer flags and a PID. On failure it
        // returns null and sets thread-local last error.
        let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if raw.is_null() {
            // SAFETY: `GetLastError` reads the current thread's last Win32 error code immediately after failure.
            let err = unsafe { GetLastError() };
            return if err == ERROR_INVALID_PARAMETER {
                ProcessState::Dead
            } else {
                ProcessState::Unknown
            };
        }
        let handle = OwnedHandle(raw);

        let mut exit_code: u32 = 0;
        // SAFETY: `handle.0` is a valid process handle opened with `PROCESS_QUERY_LIMITED_INFORMATION`, and
        // `exit_code` is a valid aligned out-pointer.
        if unsafe { GetExitCodeProcess(handle.0, &mut exit_code) } == 0 {
            return ProcessState::Unknown;
        }
        if exit_code != STILL_ACTIVE {
            return ProcessState::Dead;
        }

        let mut creation = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut exit = creation;
        let mut kernel = creation;
        let mut user = creation;
        // SAFETY: `handle.0` is a valid process handle opened with `PROCESS_QUERY_LIMITED_INFORMATION`, and all
        // four `FILETIME` pointers are valid aligned out-pointers.
        if unsafe { GetProcessTimes(handle.0, &mut creation, &mut exit, &mut kernel, &mut user) } == 0 {
            return ProcessState::Alive { started: None };
        }
        // A process that exited with code 259 (`STILL_ACTIVE`) while another process still holds a handle to it
        // has a non-zero exit time; a running process leaves `exit` zeroed.
        if exit.dwLowDateTime != 0 || exit.dwHighDateTime != 0 {
            return ProcessState::Dead;
        }
        let ticks = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
        let started = ticks.checked_sub(FILETIME_UNIX_EPOCH_DIFF).map(|since_unix| {
            let secs = since_unix / 10_000_000;
            let nanos = u32::try_from((since_unix % 10_000_000) * 100).unwrap_or(0);
            UNIX_EPOCH + Duration::new(secs, nanos)
        });
        ProcessState::Alive { started }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod platform {
    use super::ProcessState;

    pub(super) fn probe(_pid: u32) -> ProcessState {
        ProcessState::Unknown
    }
}

#[cfg(all(test, any(target_os = "linux", windows)))]
mod tests {
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, SystemTime};

    use super::{ProcessState, probe};

    fn spawn_idle() -> Child {
        #[cfg(target_os = "linux")]
        let mut cmd = {
            let mut c = Command::new("sleep");
            c.arg("60");
            c
        };
        #[cfg(windows)]
        let mut cmd = {
            let mut c = Command::new("ping");
            c.args(["-n", "60", "127.0.0.1"]);
            c
        };
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn idle child process")
    }

    #[test]
    fn child_process_is_alive_then_dead_while_still_held() {
        assert_eq!(probe(0), ProcessState::Dead);

        let mut child = spawn_idle();
        let pid = child.id();

        let state = probe(pid);
        #[allow(
            clippy::disallowed_methods,
            reason = "test verifies OS process creation time is not in the future relative to the host wall clock"
        )]
        let after = SystemTime::now();
        match state {
            ProcessState::Alive { started: Some(t) } => {
                // Allow 1 s of tolerance for Linux `/proc/stat` `btime` whole-second truncation.
                assert!(
                    t <= after + Duration::from_secs(1),
                    "start time {t:?} is in the future relative to {after:?}"
                );
            }
            other => panic!("expected Alive with start time for running child, got {other:?}"),
        }

        // Kill the child and keep `child` alive without calling `wait()` yet (a zombie on Linux, an open handle
        // on Windows): the probe must report it dead.
        child.kill().expect("kill child");
        let mut dead = false;
        for _ in 0..200 {
            if probe(pid) == ProcessState::Dead {
                dead = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            dead,
            "killed child (pid {pid}) was not reported Dead while still held: {:?}",
            probe(pid)
        );
        let _ = child.wait();
    }
}
