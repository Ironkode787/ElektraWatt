// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The session record (doc 16 §3.11): with `elektrawatt --record-session <file>` the window writes what the person does
//! as a UI script that the visual runner replays to the same state, and the committed commands beside it as a command
//! log. [`SessionRecord`] is the writer. The window hands it each input where its loop hands the input to the shell:
//! `App::dispatch` for a dispatch (an action line), `App::apply` for a setter of `app/requests.rs` (an event line, or
//! for the command search's run the lines of what it ran) and `App::answer_prompt` for a file dialog's answer (a pick
//! input). [`event_line`] writes an event line and [`event_of_line`] reads it back, for the visual runner. The new
//! record IDs the sessions minted come from the shell's tape ([`SessionRecord::tape`]): an ids line after the line that
//! minted them, which [`ids_of_line`] reads back. A line that stands for an input on one thing there names that thing
//! by what it is, never by a number the session counted it with, which a replay may count otherwise (a wait line its
//! jobs by their kinds, an event line its form, its question, its banner or its toast by its key, a pick line its
//! dialog, an action line the job or the notification of a parameter, [`Counted`]), and a replay acts only where it
//! has the same ([`There`], [`lacks`]).

use ew_viewmodel::shell::parts::dialogs::PartsDialog;
use ew_viewmodel::shell::start::dialogs::StartDialog;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use ew_viewmodel::actions::Counted;
use ew_viewmodel::ew_api::IdTape;
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::script;
use ew_viewmodel::shell::outputs::print::PrintBuild;
use ew_viewmodel::shell::{ConfirmAnswer, Dialog, DispatchEntry, ShellModel};
use serde_json::{Map, Value, json};

use crate::app::{Event, Pick};
use crate::fields::{Did, Typing};

/// The record of a session at the window: the script file, and the command log beside it.
#[derive(Debug)]
pub struct SessionRecord {
    file: File,
    /// The command log beside the script.
    log: PathBuf,
    /// The command log's text as last written.
    logged: String,
    /// The jobs and the print build running at the last look ([`SessionRecord::saw_ends`]).
    running: Ends,
    /// The ends the window took since the last input, in the order it took them.
    ended: Ends,
    /// The folders of this machine the session knows, which no line names.
    folders: Folders,
    /// The new IDs of the sessions the shell makes while it records.
    tape: IdTape,
    /// The IDs minted since the last line that wrote them and not yet written.
    minted: Vec<Uuid>,
    /// The line of a path the person types ([`typed_path`]), written once they move on.
    held: Option<Held>,
}

/// A line that sets a path the person types, held until the next input: written then, unless that input sets the same
/// path again over a setting that was done (each key typed sets it again; only the last stands). And a paste of the
/// clipboard's text, held until its own end ([`pasted`]).
#[derive(Debug)]
struct Held {
    /// What it sets: its action or `form_field`, and the parameter; [`PASTE`] for a paste.
    sets: String,
    line: String,
    /// The comments of its outcome.
    comments: Vec<String>,
    /// Whether each dispatch it made was done: a refused or a failed setting said so, and is written.
    done: bool,
}

impl SessionRecord {
    /// Makes the record at `path` with its head (the header and the comments that say how to replay it and what it
    /// does not hold), refused in words before the window opens: the record or its command log (`path` with the
    /// extension `.ewcmd`) exists, or the file cannot be made. `version` is the program's.
    ///
    /// # Errors
    ///
    /// The refusal's text, as `elektrawatt` writes it on stderr.
    pub fn create(path: &Path, version: &str) -> Result<SessionRecord, String> {
        let log = path.with_extension("ewcmd");
        if log == path {
            return Err(format!(
                "--record-session: {} is the name of its command log; give the record another extension",
                path.display()
            ));
        }
        for file in [path, log.as_path()] {
            if file.exists() {
                return Err(format!(
                    "--record-session: {} exists already; a record never writes over a file",
                    file.display()
                ));
            }
        }
        let cannot = |e: io::Error| format!("--record-session: {}: {e}", path.display());
        let file = File::options()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(cannot)?;
        let mut record = SessionRecord {
            file,
            log,
            logged: String::new(),
            running: Ends::default(),
            ended: Ends::default(),
            folders: Folders::of_machine(),
            tape: IdTape::new(),
            minted: Vec::new(),
            held: None,
        };
        let header = ordered(&[
            ("$schema", Value::from(script::SCRIPT_SCHEMA)),
            ("label", Value::from(format!("session of elektrawatt {version}"))),
            (BY_LINES.0, Value::from(BY_LINES.1)),
            (NAMED_PATHS.0, Value::from(NAMED_PATHS.1)),
        ]);
        record.write(&header).map_err(cannot)?;
        record
            .write(
                "# Replay: elektrawatt --headless --visual --keep-going --script <this file>, in a folder that holds \
                 the files it names.",
            )
            .map_err(cannot)?;
        record
            .write(
                "# Not written: the time between inputs (an ids line's IDs hold the millisecond each new record was \
                 made at), the dock's drags and layout (the tile library's pointer paths), the window's size, today's \
                 date, the platform's answers.",
            )
            .map_err(cannot)?;
        Ok(record)
    }

    /// Appends `line` and flushes it, so a crash leaves the record up to the input that caused it: the one place a
    /// line is written. A text in it that is a path in a folder the session knows ([`Folders`]) is cut first, and a
    /// comment says so.
    fn write(&mut self, line: &str) -> io::Result<()> {
        let (line, note) = self.folders.cut(line);
        for line in std::iter::once(line.as_str()).chain(note) {
            self.file.write_all(line.as_bytes())?;
            self.file.write_all(b"\n")?;
        }
        self.file.flush()
    }

    /// The tape the shell's sessions mint their new IDs on while the window records (`Frame::set_id_tape`).
    pub(crate) fn tape(&self) -> &IdTape {
        &self.tape
    }

    /// Before an input reaches the shell: what the shell logged since the last input (a frame's own work) is no
    /// input's and goes; the line of a path typed before is written, unless this input sets the same path again
    /// (`sets`, [`typed_path`]); the jobs and the print build whose ends the window took since then get the wait line
    /// that names them, where a replay takes those ends and no other (it takes none elsewhere); then `line`, held
    /// instead while it sets a path being typed. The IDs the frames minted since the last input follow the wait line,
    /// or else the pick's line (`runs_frames`), whose frames mint them in a replay; with neither, they follow the line
    /// before.
    pub(crate) fn begin(
        &mut self,
        shell: &mut ShellModel,
        line: &str,
        runs_frames: bool,
        sets: Option<String>,
    ) -> io::Result<()> {
        let _ = shell.take_dispatch_log();
        self.look(shell);
        if let Some(held) = self.held.take()
            && !(held.done && sets.as_ref() == Some(&held.sets))
        {
            self.write_held(&held)?;
        }
        self.saw_ends(shell);
        self.minted.extend(self.tape.take_minted());
        let ended = std::mem::take(&mut self.ended);
        let waited = ended != Ends::default();
        if waited {
            self.write(&ended.wait_line())?;
        }
        if waited || !runs_frames {
            self.write_ids()?;
        }
        match sets {
            Some(sets) => {
                self.held = Some(Held {
                    sets,
                    line: line.to_owned(),
                    comments: Vec::new(),
                    done: true,
                });
                Ok(())
            }
            None => self.write(line),
        }
    }

    /// The ends the window took since the last look (a frame's, after it took the ends that were in, or an input's):
    /// the jobs that ran then and run no more, in the order it took them, one look's in the order they started as one
    /// frame takes them; and the print build that ran then and that the dialog shows ended (a build the dialog left for
    /// another, or closed over, was dropped, not taken).
    pub(crate) fn saw_ends(&mut self, shell: &ShellModel) {
        let now = running_jobs(shell);
        let gone = self.running.jobs.iter().filter(|kind| !now.jobs.contains(kind));
        self.ended.jobs.extend(gone);
        let shown = shell.print_dialog().map(|d| d.generation);
        if let Some(generation) = self
            .running
            .print
            .filter(|g| now.print.is_none() && shown == Some(*g))
        {
            self.ended.print = Some(generation);
        }
        self.running = now;
    }

    /// What the window has there now for an event's line to name ([`There`]).
    pub(crate) fn there(&mut self, shell: &ShellModel) -> There {
        self.look(shell);
        There::of(shell)
    }

    /// Looks at the shell: the settings folder and the open project's become folders the session knows.
    fn look(&mut self, shell: &ShellModel) {
        if let Some(dir) = &shell.config().config_dir {
            self.folders.know(dir);
        }
        if let Some(dir) = shell.project_folder() {
            self.folders.know(dir);
        }
    }

    /// After the input: the IDs it minted, then a comment with the outcome of each dispatch the input made itself (the
    /// log's outer entries), naming the action where it is not `own`, the line's own; both wait with a held line, which
    /// they follow when it is written. A paste's line is written now, without a text the shell refused ([`pasted`]).
    /// The command log again when it changed.
    pub(crate) fn end(&mut self, shell: &mut ShellModel, own: Option<&str>) -> io::Result<()> {
        self.minted.extend(self.tape.take_minted());
        let entries: Vec<DispatchEntry> = shell
            .take_dispatch_log()
            .into_iter()
            .filter(|e| !e.nested)
            .collect();
        let comments = entries.iter().map(|e| outcome_comment(e, own));
        if let Some(held) = self.held.as_mut() {
            held.done = entries.iter().all(|e| e.outcome == "done");
            held.comments = comments.collect();
        } else {
            self.write_ids()?;
            for comment in comments {
                self.write(&comment)?;
            }
        }
        if let Some(mut paste) = self.held.take_if(|h| h.sets == PASTE) {
            if took_no_text(&entries) {
                paste.line = without_text(&paste.line);
            }
            self.write_held(&paste)?;
        }
        self.after(shell)
    }

    /// A held line written: the line, the IDs minted since (its own), the comments of its outcome.
    fn write_held(&mut self, held: &Held) -> io::Result<()> {
        self.write(&held.line)?;
        self.write_ids()?;
        for comment in &held.comments {
            self.write(comment)?;
        }
        Ok(())
    }

    /// After a run of the command search: what it ran, as the lines a replay runs (its run is not replayable: its list
    /// is ranked by this session's recent uses, which shortcuts add to unseen). `{"action":"tools.palette"}` when the
    /// run `closed` the search, then each action it dispatched with its outcome; the IDs the run minted after the last.
    pub(crate) fn ran(&mut self, shell: &mut ShellModel, closed: bool) -> io::Result<()> {
        if closed {
            self.write(&action_line("tools.palette", &Value::Object(Map::new()), shell))?;
        }
        self.minted.extend(self.tape.take_minted());
        let entries: Vec<DispatchEntry> = shell
            .take_dispatch_log()
            .into_iter()
            .filter(|e| !e.nested)
            .collect();
        for (n, entry) in entries.iter().enumerate() {
            self.write(&action_line(&entry.action, &entry.params, shell))?;
            if n + 1 == entries.len() {
                self.write_ids()?;
            }
            self.write(&outcome_comment(entry, Some(&entry.action)))?;
        }
        self.write_ids()?;
        self.after(shell)
    }

    /// The ids line of the IDs minted and not yet written: the canonical UUIDs in the order the sessions minted them,
    /// all on one line. None when there are none.
    fn write_ids(&mut self) -> io::Result<()> {
        if self.minted.is_empty() {
            return Ok(());
        }
        let ids: Vec<Value> = self
            .minted
            .drain(..)
            .map(|id| Value::from(id.to_string()))
            .collect();
        self.write(&ordered(&[("ids", Value::Array(ids))]))
    }

    /// After an input: the shell looked at ([`SessionRecord::look`]), the jobs running now (an end the input took
    /// itself is its own, which a replay's same line takes), and the command log written again, all or nothing, when
    /// its text changed.
    pub(crate) fn after(&mut self, shell: &ShellModel) -> io::Result<()> {
        self.look(shell);
        self.running = running_jobs(shell);
        let text = script::record_log(shell);
        if text == self.logged {
            return Ok(());
        }
        let name = self
            .log
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let part = ew_viewmodel::jobs::sibling_of(&self.log, &name);
        let written = std::fs::write(&part, &text).and_then(|()| std::fs::rename(&part, &self.log));
        if written.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        written?;
        self.logged = text;
        Ok(())
    }
}

/// The record ends with the path typed last, if no input came after it.
impl Drop for SessionRecord {
    fn drop(&mut self) {
        if let Some(held) = self.held.take() {
            let _ = self.write_held(&held);
        }
    }
}

/// The member of a record's header that says its replay runs by its lines (doc 16 §3.11): nothing happens by the
/// runner's own time. A hand-written script has none and runs as before.
pub(crate) const BY_LINES: (&str, &str) = ("clock", "lines");

/// The member of a record's header that says its paths are names in its folder (doc 16 §3.11), where its replay finds
/// them as it finds a pick's. A hand-written script has none: its paths go to the shell as written.
pub(crate) const NAMED_PATHS: (&str, &str) = ("paths", "names");

/// Whether `header`, a script's first line, says `member` (a session record's [`BY_LINES`], [`NAMED_PATHS`]).
pub(crate) fn says(header: &str, member: (&str, &str)) -> bool {
    serde_json::from_str::<Map<String, Value>>(header)
        .is_ok_and(|o| o.get(member.0).and_then(Value::as_str) == Some(member.1))
}

/// What the window takes the end of in a frame of its own, each by what identifies it in a replay that runs the same
/// lines: the export jobs by the words of their kinds (one of a kind runs at a time; a job's number is counted by the
/// frames too, where the platform's print takes one), the print pre-dialog's build by its generation (counted by the
/// lines alone: only `file.print` and `print.set` start one).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Ends {
    jobs: Vec<&'static str>,
    print: Option<u64>,
}

impl Ends {
    /// The wait line of these ends (`{"input":"wait","ms":100,"jobs":["package","pdf"],"print":3}`, each member where
    /// it names one), where a replay takes them and no other.
    fn wait_line(&self) -> String {
        let mut members = vec![("input", Value::from("wait")), ("ms", Value::from(100))];
        if !self.jobs.is_empty() {
            members.push(("jobs", Value::from(self.jobs.clone())));
        }
        if let Some(generation) = self.print {
            members.push(("print", Value::from(generation)));
        }
        ordered(&members)
    }
}

/// What runs in `shell` now whose end the window takes in a frame of its own ([`Ends`]).
fn running_jobs(shell: &ShellModel) -> Ends {
    let jobs = shell
        .jobs()
        .entries()
        .filter(|e| e.is_running() && e.kind.writes_file())
        .map(|e| e.kind.word())
        .collect();
    let print = shell
        .print_dialog()
        .filter(|d| matches!(d.build, PrintBuild::Building))
        .map(|d| d.generation);
    Ends { jobs, print }
}

/// What the window has there that an event acts on (doc 16 §3.11): the open form by its action, the unsaved-changes
/// question by the action it stands before, the banner by the key of its text (`Frame::banner_key`) and the
/// toasts that show by theirs, of which one of a key shows at a time. None is named by a number the session counted:
/// a window and its replay count apart whatever one of them shows and the other does not, or shows at another line.
/// An event's line names the one its event acts on, and a replay applies the event only where it has the same
/// ([`lacks`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct There {
    pub(crate) form: Option<&'static str>,
    confirm: Option<String>,
    banner: Option<String>,
    /// The toasts that show, each by its serial here and by its key.
    toasts: Vec<(u64, &'static str)>,
}

impl There {
    /// What `shell` has there.
    pub(crate) fn of(shell: &ShellModel) -> There {
        let confirm = match shell.dialog() {
            // The symbol draft's question stands before the project's for the same action.
            Some(Dialog::ConfirmDiscard {
                pending,
                symbol: true,
            }) => Some(format!("{}, symbol draft", pending.action)),
            Some(Dialog::ConfirmDiscard { pending, .. }) => Some(pending.action.to_owned()),
            // The part's question stands between the two.
            Some(Dialog::Parts(PartsDialog::ConfirmLeavePart {
                next: Some(pending), ..
            })) => Some(format!("{}, part", pending.action)),
            // The question about an earlier session's journal, by the action its Discard runs.
            Some(Dialog::Start(StartDialog::ConfirmJournalDiscard)) => {
                Some("file.discard_journal".to_owned())
            }
            _ => None,
        };
        let toasts = shell.notifications().visible();
        There {
            form: open_form(shell),
            confirm,
            banner: shell.banner_key().map(str::to_owned),
            toasts: toasts.iter().map(|n| (n.serial, n.key)).collect(),
        }
    }

    /// The thing the line of `event` names by `member` ([`named`]), as the line writes it (`null`: none).
    fn get(&self, member: &str, event: &Event) -> Value {
        let value = match (member, event) {
            ("form", _) => self.form.map(Value::from),
            ("for", _) => self.confirm.as_deref().map(Value::from),
            ("banner", _) => self.banner.as_deref().map(Value::from),
            ("toast", Event::DismissToast(serial)) => self
                .toasts
                .iter()
                .find(|(shown, _)| shown == serial)
                .map(|(_, key)| Value::from(*key)),
            _ => None,
        };
        value.unwrap_or(Value::Null)
    }
}

/// `event`, read back from the event line `line`, as a replay that has `there` applies it: a toast's close closes the
/// toast of the line's key that shows here, whatever its serial here; where none shows it closes nothing, and the line
/// lacks its toast ([`lacks`]).
pub(crate) fn event_here(event: Event, line: &Map<String, Value>, there: &There) -> Event {
    match event {
        Event::DismissToast(_) => {
            let key = line.get("toast").and_then(Value::as_str);
            let shown = there.toasts.iter().find(|(_, shown)| Some(*shown) == key);
            Event::DismissToast(shown.map_or(NO_TOAST, |(serial, _)| *serial))
        }
        other => other,
    }
}

/// The serial of no toast (they count from 1): the close of a line whose toast does not show here.
const NO_TOAST: u64 = 0;

/// The member by which the line of `event` names the one thing there the event acts on ([`There`]); `None` for an event
/// that names its own (an action) or acts on nothing there.
fn named(event: &Event) -> Option<&'static str> {
    match event {
        Event::FormField(..)
        | Event::FormTableCell(..)
        | Event::FormTableAdd
        | Event::FormTableRemove(_)
        | Event::FormSubmit => Some("form"),
        Event::Confirm(_) => Some("for"),
        Event::DismissBanner => Some("banner"),
        Event::DismissToast(_) => Some("toast"),
        _ => None,
    }
}

/// What a replay lacks of what an event line names (doc 16 §3.11): the line's naming member as the object of its note,
/// when the replay has another thing there (`there`, its own; `event` as it applies it, [`event_here`]); `None` when
/// it has the same.
pub(crate) fn lacks(event: &Event, line: &Map<String, Value>, there: &There) -> Option<Value> {
    let member = named(event)?;
    let value = line.get(member).cloned().unwrap_or(Value::Null);
    (there.get(member, event) != value).then(|| Value::Object(Map::from_iter([(member.to_owned(), value)])))
}

/// The things of one sort that `shell` holds and counts ([`Counted`]), the newest first, each with its number here and
/// the word of what it is: a job's kind, a notification's key.
fn counted(shell: &ShellModel, sort: Counted) -> Vec<(u64, &'static str)> {
    match sort {
        Counted::Job => {
            let mut jobs: Vec<_> = shell
                .jobs()
                .entries()
                .map(|e| (e.number, e.kind.word()))
                .collect();
            jobs.reverse();
            jobs
        }
        Counted::Notification => shell
            .notifications()
            .entries()
            .map(|n| (n.serial, n.key))
            .collect(),
    }
}

/// The name a record writes for the thing numbered `number` among `things` ([`counted`]): the word of what it is, and
/// from the second of that word its place among them counted from the newest (`pdf`, `pdf 2`). The things of one word
/// are made by the lines a replay runs too, so their order is the same there; their numbers need not be. `None` for a
/// number that names none.
fn name_of(things: &[(u64, &'static str)], number: u64) -> Option<String> {
    let (_, word) = things.iter().find(|(n, _)| *n == number)?;
    let mut alike = things.iter().filter(|(_, w)| w == word);
    let place = alike.position(|(n, _)| *n == number)? + 1;
    Some(if place == 1 {
        (*word).to_owned()
    } else {
        format!("{word} {place}")
    })
}

/// The number here of the thing a record names `name` ([`name_of`]); `None` where `things` holds none such.
fn number_of(things: &[(u64, &'static str)], name: &str) -> Option<u64> {
    let (word, place) = match name.rsplit_once(' ') {
        Some((word, place)) => (word, place.parse::<usize>().ok()?),
        None => (name, 1),
    };
    let mut alike = things.iter().filter(|(_, w)| *w == word);
    alike.nth(place.checked_sub(1)?).map(|(n, _)| *n)
}

/// `params` of `action` with each parameter that names a thing by its number in the session ([`Counted`]) rewritten
/// by `rename`, which is given what the parameter names and its value; `Err` with the first parameter it refuses.
fn counted_params(
    action: &str,
    params: &Value,
    rename: &dyn Fn(Counted, &Value) -> Option<Value>,
) -> Result<Value, Value> {
    let (Value::Object(members), Some(meta)) = (params, ew_viewmodel::actions::find(action)) else {
        return Ok(params.clone());
    };
    let mut renamed = members.clone();
    for (name, value) in members {
        if let Some(sort) = meta.counted(name) {
            let new = rename(sort, value)
                .ok_or_else(|| Value::Object(Map::from_iter([(name.clone(), value.clone())])))?;
            renamed.insert(name.clone(), new);
        }
    }
    Ok(Value::Object(renamed))
}

/// `params` of `action` in a replay: each job or notification a record names by what it is ([`name_of`]) as its number
/// in `shell`, which the action takes; a number (a hand-written script's) stays. `Err` with what the line lacks when
/// `shell` holds no such thing: the member and its name, as the transcript's note says it.
pub(crate) fn params_here(action: &str, params: &Value, shell: &ShellModel) -> Result<Value, Value> {
    counted_params(action, params, &|sort, value| match value {
        Value::String(name) => number_of(&counted(shell, sort), name).map(Value::from),
        other => Some(other.clone()),
    })
}

/// The comment after a line whose text named a folder of this machine and was cut ([`Folders`]).
const CUT: &str = "# a text of the line above named a folder of this machine: it holds the path's last part";

/// The folders of this machine that the session knows, of which a text that is a path in one is cut to its last part
/// (doc 16 §3.11): the person's home folder, the temporary folder, the folder the program was started in, the
/// settings folder and the folder of each project it opened, each as [`compared`] writes it. Another text is written
/// as the person typed it, a path in it too.
#[derive(Debug, Default)]
struct Folders(Vec<String>);

impl Folders {
    /// The home, temporary and starting folders.
    fn of_machine() -> Folders {
        let mut folders = Folders::default();
        let known = [
            std::env::home_dir(),
            Some(std::env::temp_dir()),
            std::env::current_dir().ok(),
        ];
        for folder in known.iter().flatten() {
            folders.know(folder);
        }
        folders
    }

    /// Knows `folder` from now on; a drive or the root, which every path is in, is no folder of a person's.
    fn know(&mut self, folder: &Path) {
        let folder = compared(&folder.to_string_lossy());
        if folder.contains('/') && !self.0.contains(&folder) {
            self.0.push(folder);
        }
    }

    /// Whether `text` is one of the folders, or a file or a folder in one.
    fn holds(&self, text: &str) -> bool {
        let text = compared(text);
        self.0.iter().any(|folder| {
            text.strip_prefix(folder.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    }

    /// `line` as it may be written, and the comment that follows it: each text of a JSON line that is a path in a
    /// folder cut to its last part ([`last_part`]), and [`CUT`] after it. A comment the writer makes holds no text a
    /// person typed, and goes as it is.
    fn cut(&self, line: &str) -> (String, Option<&'static str>) {
        let seen = compared(line);
        if !self.0.iter().any(|folder| seen.contains(folder.as_str())) {
            return (line.to_owned(), None);
        }
        let Ok(mut value) = serde_json::from_str::<Value>(line) else {
            return (line.to_owned(), None);
        };
        if !self.cut_value(&mut value) {
            return (line.to_owned(), None);
        }
        let cut = match &value {
            // `action`, `event` and `input` first, as a record reads them ([`ordered`]); the rest as `serde_json` sorts.
            Value::Object(members) => {
                let mut members: Vec<(&str, Value)> =
                    members.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
                members.sort_by_key(|(name, _)| !matches!(*name, "action" | "event" | "input"));
                ordered(&members)
            }
            other => other.to_string(),
        };
        (cut, Some(CUT))
    }

    /// Cuts each text in `value` that is a path in a folder to its last part ([`Folders::cut`]); whether one was.
    fn cut_value(&self, value: &mut Value) -> bool {
        match value {
            Value::String(text) if self.holds(text) => {
                *text = last_part(text);
                true
            }
            Value::Array(items) => items.iter_mut().fold(false, |cut, v| self.cut_value(v) | cut),
            Value::Object(members) => members.values_mut().fold(false, |cut, v| self.cut_value(v) | cut),
            _ => false,
        }
    }
}

/// `text` as this machine compares folders: `\` read as `/`, a doubled separator, a trailing one and Windows' verbatim
/// prefix dropped, and on Windows in lower case, whose file names ignore it.
fn compared(text: &str) -> String {
    let mut text = text.replace('\\', "/");
    while text.contains("//") {
        text = text.replace("//", "/");
    }
    let text = text.strip_prefix("/?/").unwrap_or(&text).trim_end_matches('/');
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_owned()
    }
}

/// The comment after a line: the outcome's word, a refusal's key, and the action where it is not `own`.
fn outcome_comment(entry: &DispatchEntry, own: Option<&str>) -> String {
    let mut comment = format!("# {}", entry.outcome);
    if let Some(reason) = entry.reason {
        comment.push(' ');
        comment.push_str(reason);
    }
    if own != Some(entry.action.as_str()) {
        comment.push_str(&format!(" ({})", entry.action));
    }
    comment
}

/// A JSON object of `members` in their order (the record reads `action`, `event` and `input` first).
fn ordered(members: &[(&str, Value)]) -> String {
    let inner: Vec<String> = members
        .iter()
        .map(|(name, value)| format!("{}:{value}", Value::from(*name)))
        .collect();
    format!("{{{}}}", inner.join(","))
}

/// The action line of a dispatch in `shell`, each parameter that takes a path written as its last part ([`paths_of`])
/// and each that names a job or a notification by its number here written by what that is ([`name_of`]; a number
/// that names none here stays); parameters that are no object (the window's `null` for none) are left out, as a
/// script reads none.
pub(crate) fn action_line(action: &str, params: &Value, shell: &ShellModel) -> String {
    let mut members = vec![("action", Value::from(action))];
    if params.is_object() {
        let params = paths_of(action, params, &last_part);
        let named = counted_params(action, &params, &|sort, value| {
            let name = value.as_u64().and_then(|n| name_of(&counted(shell, sort), n));
            Some(name.map_or_else(|| value.clone(), Value::from))
        });
        members.push(("params", named.unwrap_or(params)));
    }
    ordered(&members)
}

/// Whether `action` takes its parameter `param` as a path, by its signature.
fn takes_path(action: &str, param: &str) -> bool {
    ew_viewmodel::actions::find(action).is_some_and(|a| a.takes_path(param))
}

/// The action of the form dialog that is open, whose signature says which of its fields hold a path.
pub(crate) fn open_form(shell: &ShellModel) -> Option<&'static str> {
    match shell.dialog() {
        Some(Dialog::Form(form)) => Some(form.action),
        _ => None,
    }
}

/// `params` of `action` with `path` applied to the text of each parameter the action takes as a path: a record writes
/// its last part, a replay finds that in the record's folder ([`found_in`]).
fn paths_of(action: &str, params: &Value, path: &dyn Fn(&str) -> String) -> Value {
    let Value::Object(members) = params else {
        return params.clone();
    };
    let of = |value: &Value| match value {
        Value::String(text) => Value::String(path(text)),
        other => other.clone(),
    };
    let members = members.iter().map(|(name, value)| {
        let value = match value {
            Value::Array(items) if takes_path(action, name) => Value::Array(items.iter().map(of).collect()),
            value if takes_path(action, name) => of(value),
            other => other.clone(),
        };
        (name.clone(), value)
    });
    Value::Object(members.collect())
}

/// `event` with `path` applied to each path it holds: the text of a field the open `form` takes as a path, and the
/// paths among the parameters of the action an ask or a disabled click names.
fn event_paths(event: &Event, form: Option<&str>, path: &dyn Fn(&str) -> String) -> Event {
    match event {
        Event::FormField(field, text) if form.is_some_and(|f| takes_path(f, field)) => {
            Event::FormField(field.clone(), path(text))
        }
        Event::SymbolAsk(action, params) => Event::SymbolAsk(action, paths_of(action, params, path)),
        Event::DisabledClick(action, params) => Event::DisabledClick(action, paths_of(action, params, path)),
        Event::Typing(typing) => match typing.seen() {
            Did::Typed { field, text, name } if field.holds_path() => {
                Event::Typing(Typing::replayed(Did::Typed {
                    field: field.clone(),
                    text: path(text),
                    name: name.clone(),
                }))
            }
            _ => event.clone(),
        },
        other => other.clone(),
    }
}

/// What a line sets when it sets a path the person types: a screen's own control (a hidden action) called with one
/// parameter, which it takes as a path (the New project dialog's and the wizard's Folder, the wizard's logo). Its line
/// is held until they move on ([`SessionRecord::begin`]); `None` for any other line.
pub(crate) fn typed_path(action: &str, params: &Value) -> Option<String> {
    let Value::Object(members) = params else {
        return None;
    };
    let mut names = members.keys();
    let (Some(name), None) = (names.next(), names.next()) else {
        return None;
    };
    ew_viewmodel::actions::find(action)
        .is_some_and(|a| a.hidden && a.takes_path(name))
        .then(|| format!("{action} {name}"))
}

/// [`typed_path`] for an event: a form's field the open `form` takes as a path (Save as template's Folder), and every
/// text field that takes its text when it is left, each key of which sets the text again.
pub(crate) fn typed_field(event: &Event, form: Option<&str>) -> Option<String> {
    match event {
        Event::FormField(field, _) if form.is_some_and(|f| takes_path(f, field)) => {
            Some(format!("form_field {field}"))
        }
        Event::Typing(typing) => match typing.seen() {
            Did::Typed { field, .. } => Some(format!("typed {}", json!(field))),
            _ => None,
        },
        _ => None,
    }
}

/// What a held paste sets ([`Held`]): no typed path's (theirs name an action or a field and a parameter).
const PASTE: &str = "paste";

/// What a line holds when it pastes the clipboard's text (an action that reads the clipboard, given the text): it is
/// written at its own end, when the outcome says whether the shell took the text ([`SessionRecord::end`]); `None` for
/// any other line.
pub(crate) fn pasted(action: &str, params: &Value) -> Option<String> {
    let reads = ew_viewmodel::actions::find(action).is_some_and(|a| a.reads_clipboard);
    (reads && params.get("text").is_some_and(Value::is_string)).then(|| PASTE.to_owned())
}

/// Whether the paste of `entries` (its own dispatch, the first) took nothing of its text: it was refused, but for the
/// paste choice card (`reason-paste-versions`), which keeps the text for the choice a later line makes.
fn took_no_text(entries: &[DispatchEntry]) -> bool {
    entries
        .first()
        .is_some_and(|e| e.outcome == "refused" && e.reason != Some("reason-paste-versions"))
}

/// The paste's line `line` without its text: as many empty lines as the text had, what the person pasted and never what
/// the clipboard held. A replay refuses it as the window refused the text (no fragment's header), and its clipboard
/// counts as many lines.
fn without_text(line: &str) -> String {
    let Ok(Value::Object(mut members)) = serde_json::from_str::<Value>(line) else {
        return line.to_owned();
    };
    if let Some(Value::Object(params)) = members.get_mut("params")
        && let Some(Value::String(text)) = params.get_mut("text")
    {
        *text = "\n".repeat(text.lines().count());
    }
    let member = |name: &str| members.get(name).cloned().unwrap_or(Value::Null);
    ordered(&[("action", member("action")), ("params", member("params"))])
}

/// `params` of `action` in a record's replay: each path, a name in the record's folder, found in `dir` as a pick's is.
pub(crate) fn params_found_in(action: &str, params: &Value, dir: &Path) -> Value {
    paths_of(action, params, &|name| found_in(name, dir))
}

/// `event` in a record's replay, the open `form`'s (an event line's paths, as [`params_found_in`]).
pub(crate) fn event_found_in(event: &Event, form: Option<&str>, dir: &Path) -> Event {
    event_paths(event, form, &|name| found_in(name, dir))
}

/// The name `name` in `dir`; an empty name (a path typed away, a drive's root) stays empty.
fn found_in(name: &str, dir: &Path) -> String {
    if name.is_empty() {
        return String::new();
    }
    dir.join(name).to_string_lossy().into_owned()
}

/// The pick input of a file dialog's answer: the dialog by the action that asked for it (`for`), the file by its name,
/// none when the dialog was cancelled or the system has none.
pub(crate) fn pick_line(pick: &Pick, asked_by: &str) -> String {
    let mut members = vec![("input", Value::from("pick")), ("for", Value::from(asked_by))];
    let name = |path: &std::path::PathBuf| Value::from(last_part(&path.to_string_lossy()));
    match pick {
        Pick::Path(path) => members.push(("path", name(path))),
        Pick::Paths(paths) => members.push(("paths", paths.iter().map(name).collect())),
        Pick::Cancelled | Pick::Unavailable => {}
    }
    ordered(&members)
}

/// The last part of the path `text`, its file's or its folder's name: a record names no folder of the machine it was
/// made on. A path without one (a drive's root, `..`, an empty text) is written empty, and so is the person's home
/// folder, whose last part is their name.
fn last_part(text: &str) -> String {
    if std::env::home_dir().is_some_and(|home| compared(&home.to_string_lossy()) == compared(text)) {
        return String::new();
    }
    Path::new(text)
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// The word of an answer of the unsaved-changes dialog.
fn answer_word(answer: ConfirmAnswer) -> &'static str {
    match answer {
        ConfirmAnswer::Save => "save",
        ConfirmAnswer::Discard => "discard",
        ConfirmAnswer::Cancel => "cancel",
    }
}

/// The event line of a setter (doc 16 §3.11) with what the window has `there`, each path it holds written as its last
/// part ([`event_paths`]) and the one thing there it acts on named ([`named`]: the form, the question, the banner,
/// the toast);
/// `None` for an event no line of its own stands for: an action and Go to's Go (`App::dispatch` writes their action
/// lines), the command search's run (the lines of what it ran), and the setters whose effect a later line carries or
/// that are the platform's.
pub(crate) fn event_line(event: &Event, there: &There) -> Option<String> {
    let mut line = setter_line(event, there.form)?;
    let Some(member) = named(event) else {
        return Some(line);
    };
    let thing = there.get(member, event);
    if !thing.is_null() {
        // After the event's kind, its first member (`{"event":"form_submit","form":"pages.copy"}`).
        let at = line.find([',', '}']).unwrap_or(line.len());
        line.insert_str(at, &format!(",{}:{thing}", Value::from(member)));
    }
    Some(line)
}

/// The event line of a setter at the open `form`, without what it acts on ([`event_line`]).
fn setter_line(event: &Event, form: Option<&str>) -> Option<String> {
    let kind = |name: &str| ("event", Value::from(name));
    let line = match &event_paths(event, form, &last_part) {
        Event::FormField(field, text) => ordered(&[
            kind("form_field"),
            ("field", Value::from(field.as_str())),
            ("text", Value::from(text.as_str())),
        ]),
        Event::FormTableCell(row, column, text) => {
            let mut members = vec![kind("form_table_cell"), ("row", Value::from(*row))];
            members.extend(column.map(|c| ("column", Value::from(c))));
            members.push(("text", Value::from(text.as_str())));
            ordered(&members)
        }
        Event::FormTableAdd => ordered(&[kind("form_table_add")]),
        Event::FormTableRemove(row) => ordered(&[kind("form_table_remove"), ("row", Value::from(*row))]),
        Event::FormSubmit => ordered(&[kind("form_submit")]),
        Event::Confirm(answer) => ordered(&[kind("confirm"), ("answer", Value::from(answer_word(*answer)))]),
        Event::SymbolAsk(action, params) => ordered(&[
            kind("symbol_ask"),
            ("action", Value::from(*action)),
            ("params", params.clone()),
        ]),
        Event::DismissBanner => ordered(&[kind("banner_dismiss")]),
        Event::DismissToast(_) => ordered(&[kind("toast_dismiss")]),
        Event::DisabledClick(action, params) => ordered(&[
            kind("disabled_click"),
            ("action", Value::from(*action)),
            ("params", params.clone()),
        ]),
        Event::Typing(typing) => match typing.seen() {
            Did::Typed { field, text, name } => ordered(&[
                kind("typed"),
                ("in", json!(field)),
                ("text", Value::from(text.as_str())),
                ("name", Value::from(name.as_str())),
            ]),
            Did::Dropped { field } => ordered(&[kind("typed_dropped"), ("in", json!(field))]),
            Did::Given => ordered(&[kind("typed_given")]),
            // `App::apply` sends a left field's text by its action, which has its own line.
            Did::Left { .. } => return None,
        },
        Event::Action(..)
        | Event::GotoGo(_)
        | Event::PaletteRun
        | Event::PaletteClick(_)
        | Event::PaletteQuery(_)
        | Event::PaletteMove(_)
        | Event::PaletteField(..)
        | Event::GotoText(_)
        | Event::WorkspaceText(_)
        | Event::JunctionRow(_)
        | Event::Reader(_)
        | Event::OpenPrivacy => return None,
    };
    Some(line)
}

/// Reads an event line's object back into the event (the visual runner); the error names what is wrong.
pub(crate) fn event_of_line(o: &Map<String, Value>) -> Result<Event, String> {
    let kind = o
        .get("event")
        .and_then(Value::as_str)
        .ok_or_else(|| "`event` names the event".to_owned())?;
    let members: &[&str] = match kind {
        "form_field" => &["field", "text"],
        "form_table_cell" => &["row", "column", "text"],
        "form_table_add" | "form_submit" | "banner_dismiss" | "toast_dismiss" | "typed_given" => &[],
        "typed" => &["in", "text", "name"],
        "typed_dropped" => &["in"],
        "form_table_remove" => &["row"],
        "confirm" => &["answer"],
        "symbol_ask" | "disabled_click" => &["action", "params"],
        other => return Err(format!("unknown event `{other}`")),
    };
    let text = |name: &str| {
        o.get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("`{name}` is a text"))
    };
    let number = |name: &str| {
        o.get(name)
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("`{name}` is a whole number"))
    };
    let index = |name: &str| number(name).and_then(|n| usize::try_from(n).map_err(|e| e.to_string()));
    // The action as the registry names it (a script's action line is read the same way).
    let action = || {
        let name = text("action")?;
        ew_viewmodel::actions::find(&name)
            .map(|meta| meta.id)
            .ok_or_else(|| format!("unknown action `{name}`"))
    };
    let params = || match o.get("params") {
        None => Ok(Value::Object(Map::new())),
        Some(p @ Value::Object(_)) => Ok(p.clone()),
        Some(_) => Err("`params` is an object".to_owned()),
    };
    let typed_in = || {
        let field = o.get("in").cloned().unwrap_or(Value::Null);
        serde_json::from_value(field).map_err(|e| format!("`in` names a text field: {e}"))
    };
    let typing = |did| Event::Typing(Typing::replayed(did));
    let event = match kind {
        "typed" => typing(Did::Typed {
            field: typed_in()?,
            text: text("text")?,
            name: text("name")?,
        }),
        "typed_dropped" => typing(Did::Dropped { field: typed_in()? }),
        "typed_given" => typing(Did::Given),
        "form_field" => Event::FormField(text("field")?, text("text")?),
        "form_table_cell" => {
            let column = match o.get("column") {
                None => None,
                Some(_) => Some(index("column")?),
            };
            Event::FormTableCell(index("row")?, column, text("text")?)
        }
        "form_table_add" => Event::FormTableAdd,
        "form_table_remove" => Event::FormTableRemove(index("row")?),
        "form_submit" => Event::FormSubmit,
        "confirm" => Event::Confirm(match text("answer")?.as_str() {
            "save" => ConfirmAnswer::Save,
            "discard" => ConfirmAnswer::Discard,
            "cancel" => ConfirmAnswer::Cancel,
            _ => return Err("`answer` is save, discard or cancel".to_owned()),
        }),
        "symbol_ask" => Event::SymbolAsk(action()?, params()?),
        "disabled_click" => Event::DisabledClick(action()?, params()?),
        "banner_dismiss" => Event::DismissBanner,
        // Its toast is the one of the line's key that shows where the line is applied ([`event_here`]).
        _ => Event::DismissToast(NO_TOAST),
    };
    // Besides its own members, the one that names what it acts on, which a replay checks ([`lacks`]).
    let names = named(&event);
    if let Some(extra) = o
        .keys()
        .find(|k| *k != "event" && !members.contains(&k.as_str()) && Some(k.as_str()) != names)
    {
        return Err(format!("unknown member `{extra}` of `{kind}`"));
    }
    Ok(event)
}

/// Reads an ids line's object back into its IDs, each a new record's (UUIDv7), for the visual runner; the error names
/// what is wrong.
pub(crate) fn ids_of_line(o: &Map<String, Value>) -> Result<Vec<Uuid>, String> {
    if let Some(extra) = o.keys().find(|k| *k != "ids") {
        return Err(format!("unknown member `{extra}` of an ids line"));
    }
    let Some(Value::Array(items)) = o.get("ids") else {
        return Err("`ids` is a list of IDs".to_owned());
    };
    items
        .iter()
        .map(|item| {
            let text = item.as_str().ok_or_else(|| "`ids` is a list of IDs".to_owned())?;
            match Uuid::try_parse(text) {
                Ok(id) if id.get_version_num() == 7 => Ok(id),
                _ => Err(format!("`{text}` is not the ID of a new record")),
            }
        })
        .collect()
}

/// Each kind of setter line, written where the window applies its frame's events ([`App::apply`]) and replayed with the
/// visual runner to the same state; the record's refusals; a record that cannot be written. The whole loop (the file
/// dialog's answer, a station drawn over two pages, the project's bytes) is `tests/it/session_record.rs`'s.
///
/// [`App::apply`]: crate::app::App
#[cfg(test)]
mod record_tests {
    use super::*;
    use crate::app::{App, NoPlatform};
    use crate::clock::Clock;
    use crate::headless::{HeadlessArgs, ScriptSource};
    use crate::visual::{self, Driver, Geometry};
    use ew_testdir::Tmp;
    use ew_viewmodel::script::state_json;
    use ew_viewmodel::shell::{Mode, Outcome, ShellConfig};
    use serde_json::json;

    fn done(shell: &mut ShellModel, action: &str, params: Value) {
        assert_eq!(
            shell.dispatch(action, &params),
            Outcome::Done,
            "{action} {params}"
        );
    }

    /// The copy `name` of the sample opened in `shell` at `folio`.
    fn open(shell: &mut ShellModel, tmp: &Tmp, name: &str, folio: &str) {
        let project = tmp.sample(name);
        done(shell, "file.open", json!({ "dir": project }));
        done(shell, "page.goto", json!({ "folio": folio }));
    }

    /// A window without frames on a copy of the sample at `folio`, on the visual runner's canvas (the state names it),
    /// its session recorded from here on.
    fn window(tmp: &Tmp, folio: &str) -> App {
        let mut shell = ShellModel::new(
            Mode::Gui,
            ShellConfig::in_dir(&tmp.path("window-config"), "0.0.0-test"),
        );
        done(
            &mut shell,
            "settings.set",
            json!({"key": "canvas_backend", "value": "cpu"}),
        );
        open(&mut shell, tmp, "window/s.ew", folio);
        let mut app = App::new(shell, Box::new(NoPlatform), None, Clock::Frame);
        let record =
            SessionRecord::create(&tmp.path("window/session.ewui"), "0.0.0-test").expect("the record");
        app.record_session(record);
        app
    }

    /// The record of `app`'s session, replayed by the visual runner on another copy of the sample at `folio`: the
    /// record's text, after every line of it ran (`code` 0; 1 when a line the window saw refused or fail is in it),
    /// the window's state and the replay's.
    fn replay(tmp: &Tmp, mut app: App, folio: &str, code: i32) -> (String, String, String) {
        let window = state_json(app.shell());
        app.shell_mut().shutdown();
        let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
        let config = ShellConfig::in_dir(&tmp.path("replay-config"), "0.0.0-test");
        let mut driver = Driver::in_folder(config, None, tmp.path("replay")).expect("the visual driver");
        open(driver.shell_mut(), tmp, "replay/s.ew", folio);
        let script = tmp.path("replay/session.ewui");
        std::fs::write(&script, &text).unwrap();
        let args = HeadlessArgs {
            script: ScriptSource::File(script),
            record: None,
            config_dir: None,
            keep_going: true,
            visual: true,
            frames: None,
            no_frames: true,
            geometry: Geometry::DEFAULT,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            visual::run_driver(&mut driver, &args, &mut io::empty(), &mut out, &mut err),
            code,
            "every line ran: {}\n{}\nthe record:\n{text}",
            String::from_utf8_lossy(&err),
            String::from_utf8_lossy(&out)
        );
        let replayed = state_json(driver.shell_mut());
        driver.shell_mut().shutdown();
        (text, window, replayed)
    }

    /// The record's lines after its head (the header and its two comments).
    fn body(text: &str) -> Vec<&str> {
        text.lines().skip(3).collect()
    }

    /// Copy pages…'s form, its table and a field filled and submitted: each setter its event line (a setter that
    /// dispatches nothing has no outcome to write), the submit's dispatch its outcome; the replay copies the same page.
    #[test]
    fn a_form_filled_and_submitted_replays_as_its_event_lines() {
        let tmp = Tmp::new("ew-ui-record");
        // A page of its own: nothing on it that its copy's would join.
        let mut app = window(&tmp, "101");
        let pages = app.shell().page_count();
        app.dispatch_from_window(
            "page.new",
            &json!({"folio": "150", "type": "multi_line", "title": "Spare 1"}),
        );
        app.dispatch_from_window("pages.copy", &json!({}));
        for event in [
            Event::FormTableAdd,
            Event::FormTableRemove(1),
            Event::FormTableCell(0, None, "Spare 1".to_owned()),
            Event::FormTableCell(0, Some(0), "Spare 2".to_owned()),
            Event::FormField("after".to_owned(), "150".to_owned()),
            Event::FormSubmit,
        ] {
            app.apply(event);
        }
        assert!(
            app.shell().dialog().is_none(),
            "the form was taken: {:?}",
            app.shell().dialog()
        );
        app.dispatch_from_window("preview.apply", &json!({}));
        app.dispatch_from_window("file.save", &json!({}));
        assert_eq!(app.shell().page_count(), pages + 2, "a page made and copied");
        let (text, window, replayed) = replay(&tmp, app, "101", 0);
        assert_eq!(
            body(&text)[2..11],
            [
                r#"{"action":"pages.copy","params":{}}"#,
                "# done",
                r#"{"event":"form_table_add","form":"pages.copy"}"#,
                r#"{"event":"form_table_remove","form":"pages.copy","row":1}"#,
                r#"{"event":"form_table_cell","form":"pages.copy","row":0,"text":"Spare 1"}"#,
                r#"{"event":"form_table_cell","form":"pages.copy","row":0,"column":0,"text":"Spare 2"}"#,
                r#"{"event":"form_field","form":"pages.copy","field":"after","text":"150"}"#,
                r#"{"event":"form_submit","form":"pages.copy"}"#,
                "# done (pages.copy)",
            ]
        );
        assert_eq!(replayed, window);
    }

    /// The unsaved-changes dialog answered Discard: the answer's line, the closing it lets through its outcome.
    #[test]
    fn an_answer_to_the_unsaved_changes_dialog_replays_as_its_line() {
        let tmp = Tmp::new("ew-ui-record");
        let mut app = window(&tmp, "101");
        app.dispatch_from_window("select.set", &json!({"refs": ["tag:-101F1"]}));
        app.dispatch_from_window(
            "props.set",
            &json!({"row": "device/function_text", "value": "Spare"}),
        );
        app.dispatch_from_window("file.close", &json!({}));
        app.apply(Event::Confirm(ConfirmAnswer::Discard));
        let (text, window, replayed) = replay(&tmp, app, "101", 0);
        assert!(
            text.contains(
                "{\"event\":\"confirm\",\"for\":\"file.close\",\"answer\":\"discard\"}\n# done (file.close)\n"
            ),
            "{text}"
        );
        assert_eq!(replayed, window);
        assert!(
            window.contains(r#""project":null"#),
            "the project closed: {window}"
        );
    }

    /// The symbol editor's way to an action that drops its draft, with no draft in hand: the line, then the action's
    /// outcome; the replay opens the same editor.
    #[test]
    fn a_symbol_editor_ask_replays_as_its_line() {
        let tmp = Tmp::new("ew-ui-record");
        let mut app = window(&tmp, "104");
        app.apply(Event::SymbolAsk("parts.new_symbol", json!({})));
        let (text, window, replayed) = replay(&tmp, app, "104", 0);
        assert_eq!(
            body(&text),
            [
                r#"{"event":"symbol_ask","action":"parts.new_symbol","params":{}}"#,
                "# done (parts.new_symbol)"
            ]
        );
        assert_eq!(replayed, window);
        assert!(
            window.contains("\"symbol_editor\""),
            "the editor opened: {window}"
        );
    }

    /// A banner, a toast and a disabled command's reason, each dismissed or asked for by its line: the banner by its
    /// kind (an action's failure keeps no key), the toast by its key.
    #[test]
    fn the_banner_and_toast_closes_and_a_disabled_click_replay_as_their_lines() {
        let tmp = Tmp::new("ew-ui-record");
        let mut app = window(&tmp, "101");
        // A failure the window reports as a banner (the replay counts its line as not done).
        app.dispatch_from_window("page.goto", &json!({"folio": "no such folio"}));
        assert!(app.shell().banner().is_some(), "a banner");
        app.apply(Event::DismissBanner);
        app.dispatch_from_window("select.set", &json!({"refs": ["tag:-101F1", "tag:-102F1"]}));
        app.dispatch_from_window(
            "props.set",
            &json!({"row": "device/function_text", "value": "Spare"}),
        );
        let (serial, key) = app
            .shell()
            .notifications()
            .visible()
            .first()
            .map(|n| (n.serial, n.key))
            .expect("the edit's toast");
        app.apply(Event::DismissToast(serial));
        app.apply(Event::DisabledClick("edit.redo", json!({})));
        app.dispatch_from_window("file.save", &json!({}));
        let (text, window, replayed) = replay(&tmp, app, "101", 1);
        for line in [
            r#"{"event":"banner_dismiss","banner":"failed"}"#.to_owned(),
            format!(r#"{{"event":"toast_dismiss","toast":"{key}"}}"#),
            r#"{"event":"disabled_click","action":"edit.redo","params":{}}"#.to_owned(),
        ] {
            assert!(text.lines().any(|l| l == line), "{line} in {text}");
        }
        assert_eq!(replayed, window);
    }

    /// A run of the command search is written as what it ran: the search's closing and the action it chose, which a
    /// replay runs without the search's ranking.
    #[test]
    fn a_run_of_the_command_search_replays_as_the_action_it_ran() {
        let tmp = Tmp::new("ew-ui-record");
        let mut app = window(&tmp, "104");
        app.dispatch_from_window("tools.palette", &json!({}));
        app.apply(Event::PaletteQuery("next page".to_owned()));
        app.apply(Event::PaletteRun);
        let (text, window, replayed) = replay(&tmp, app, "104", 0);
        assert_eq!(
            body(&text),
            [
                r#"{"action":"tools.palette","params":{}}"#,
                "# done",
                "# the command search runs its entry",
                r#"{"action":"tools.palette","params":{}}"#,
                r#"{"action":"page.next"}"#,
                "# done",
            ]
        );
        assert_eq!(replayed, window);
    }

    /// A line names no folder: a parameter its action takes as a path is written as its last part, a form's field its
    /// form's action takes so as well, a file dialog's answer as the file's name; a text goes as it is, whatever it
    /// holds; and an event line reads back as the event it was written from.
    #[test]
    fn lines_name_no_folder_and_event_lines_read_back() {
        let tmp = Tmp::new("ew-ui-record");
        let shell = ShellModel::new(Mode::Gui, ShellConfig::in_dir(&tmp.path("config"), "0.0.0-test"));
        let folder = std::env::temp_dir().join("plans");
        let file = folder.join("s.ew");
        assert_eq!(
            action_line("file.open", &json!({"dir": file, "read_only": true}), &shell),
            r#"{"action":"file.open","params":{"dir":"s.ew","read_only":true}}"#
        );
        let name = json!({"name": folder});
        assert_eq!(
            action_line("new_project.set", &name, &shell),
            format!(r#"{{"action":"new_project.set","params":{name}}}"#)
        );
        assert_eq!(
            action_line("app.quit", &Value::Null, &shell),
            r#"{"action":"app.quit"}"#
        );
        assert_eq!(
            pick_line(&Pick::Path(file.clone()), "file.open"),
            r#"{"input":"pick","for":"file.open","path":"s.ew"}"#
        );
        assert_eq!(
            pick_line(&Pick::Cancelled, "file.open"),
            r#"{"input":"pick","for":"file.open"}"#
        );
        // Several files picked together, and the action that takes them.
        let both = vec![file.clone(), folder.join("t.ew")];
        assert_eq!(
            pick_line(&Pick::Paths(both.clone()), "parts.import"),
            r#"{"input":"pick","for":"parts.import","paths":["s.ew","t.ew"]}"#
        );
        assert_eq!(
            action_line("parts.import", &json!({"paths": both}), &shell),
            r#"{"action":"parts.import","params":{"paths":["s.ew","t.ew"]}}"#
        );
        // Save as template…'s form, whose action takes its Folder as a path; the unsaved-changes question before
        // Close; the banner of a save that failed; the edit's toast, the seventh the session showed.
        let there = There {
            form: Some("project.save_as_template"),
            confirm: Some("file.close".to_owned()),
            banner: Some("error-save".to_owned()),
            toasts: vec![(7, "edit")],
        };
        for event in [
            Event::FormField("folder".to_owned(), file.to_string_lossy().into_owned()),
            Event::FormTableCell(2, Some(1), "A".to_owned()),
            Event::FormTableCell(0, None, "B".to_owned()),
            Event::FormTableAdd,
            Event::FormTableRemove(3),
            Event::FormSubmit,
            Event::Confirm(ConfirmAnswer::Save),
            Event::SymbolAsk("parts.new_symbol", json!({"key": "x"})),
            Event::DismissBanner,
            Event::DismissToast(7),
            Event::DisabledClick("edit.undo", json!({})),
        ] {
            let line = event_line(&event, &there).expect("an event line");
            assert!(!line.contains(&*folder.to_string_lossy()), "{line}");
            let Ok(Value::Object(o)) = serde_json::from_str(&line) else {
                panic!("{line} is an object");
            };
            let read = event_of_line(&o).unwrap_or_else(|e| panic!("{line}: {e}"));
            let read = event_here(read, &o, &there);
            assert_eq!(event_line(&read, &there).as_deref(), Some(line.as_str()));
        }
        assert_eq!(
            event_line(&Event::FormSubmit, &there).as_deref(),
            Some(r#"{"event":"form_submit","form":"project.save_as_template"}"#)
        );
        assert_eq!(
            event_line(&Event::DismissToast(7), &there).as_deref(),
            Some(r#"{"event":"toast_dismiss","toast":"edit"}"#)
        );
        let wrong = |v: Value| event_of_line(v.as_object().unwrap()).unwrap_err();
        assert_eq!(wrong(json!({"event": "drag"})), "unknown event `drag`");
        assert_eq!(
            wrong(json!({"event": "confirm", "answer": "maybe"})),
            "`answer` is save, discard or cancel"
        );
        assert_eq!(
            wrong(json!({"event": "symbol_ask", "action": "no.such"})),
            "unknown action `no.such`"
        );
        assert_eq!(
            wrong(json!({"event": "form_submit", "x": 1})),
            "unknown member `x` of `form_submit`"
        );
    }

    /// A job or a notification is named by the word of what it is and, from the second of that word, by its place
    /// among them from the newest; the name finds it again where the things have other numbers, and names none where
    /// there is no such thing.
    #[test]
    fn a_counted_thing_is_named_by_its_word_and_its_place_from_the_newest() {
        let window = [(9, "pdf"), (7, "package"), (4, "pdf")];
        let replay = [(5, "pdf"), (3, "package"), (2, "pdf")];
        for (number, name, there) in [(9, "pdf", 5), (4, "pdf 2", 2), (7, "package", 3)] {
            assert_eq!(name_of(&window, number).as_deref(), Some(name));
            assert_eq!(number_of(&replay, name), Some(there), "{name}");
        }
        assert_eq!(name_of(&window, 1), None);
        for none in ["dxf", "pdf 3", "pdf 0", "pdf x"] {
            assert_eq!(number_of(&replay, none), None, "{none}");
        }
    }

    /// A text typed into a field its form's action types `text` (New page's Title): one that is a path in a folder the
    /// session knows is written as its last part, the person's home folder itself as nothing, and a comment after it
    /// says so; a text that holds such a path in a sentence is written as typed.
    #[test]
    fn a_text_that_is_a_path_in_a_known_folder_is_cut_and_another_is_written_as_typed() {
        let tmp = Tmp::new("ew-ui-record");
        let mut app = window(&tmp, "101");
        let project = app.shell().project_folder().expect("the project").to_path_buf();
        let home = std::env::home_dir().expect("a home folder");
        let plans = project.join("plans").to_string_lossy().into_owned();
        let sentence = format!("Copy of {plans}");
        app.dispatch_from_window("page.new", &json!({}));
        assert_eq!(open_form(app.shell()), Some("page.new"));
        for typed in [&plans, &home.to_string_lossy().into_owned(), &sentence] {
            app.apply(Event::FormField("title".to_owned(), typed.clone()));
        }
        let text = std::fs::read_to_string(tmp.path("window/session.ewui")).unwrap();
        let cut = |title: &str| {
            format!(
                "{{\"event\":\"form_field\",\"field\":\"title\",\"form\":\"page.new\",\"text\":\"{title}\"}}\n{CUT}\n"
            )
        };
        assert!(text.contains(&cut("plans")), "{text}");
        assert!(text.contains(&cut("")), "{text}");
        let typed = format!(
            "{{\"event\":\"form_field\",\"form\":\"page.new\",\"field\":\"title\",\"text\":{}}}\n",
            Value::from(sentence.as_str())
        );
        assert!(
            text.contains(&typed) && !text.contains(&format!("{typed}{CUT}")),
            "{text}"
        );
    }

    /// The record is refused in words before the window opens: over a file that exists (the record or its command
    /// log), under the command log's own name, or where no file can be made.
    #[test]
    fn a_record_is_refused_where_it_would_write_over_a_file_or_cannot_be_made() {
        let tmp = Tmp::new("ew-ui-record");
        let refused = |path: &Path| SessionRecord::create(path, "0.0.0-test").unwrap_err();
        let made = tmp.path("s.ewui");
        let _record = SessionRecord::create(&made, "0.0.0-test").expect("the record");
        assert_eq!(
            refused(&made),
            format!(
                "--record-session: {} exists already; a record never writes over a file",
                made.display()
            )
        );
        std::fs::write(tmp.path("t.ewcmd"), "").unwrap();
        assert_eq!(
            refused(&tmp.path("t.ewui")),
            format!(
                "--record-session: {} exists already; a record never writes over a file",
                tmp.path("t.ewcmd").display()
            )
        );
        assert_eq!(
            refused(&tmp.path("u.ewcmd")),
            format!(
                "--record-session: {} is the name of its command log; give the record another extension",
                tmp.path("u.ewcmd").display()
            )
        );
        let nowhere = tmp.path("no folder").join("s.ewui");
        assert!(
            refused(&nowhere).starts_with(&format!("--record-session: {}: ", nowhere.display())),
            "{}",
            refused(&nowhere)
        );
    }

    /// A record that cannot be written stops with a banner and the window goes on: its command log cannot take the
    /// place of the folder made at its name.
    #[test]
    fn a_record_that_cannot_be_written_stops_with_a_banner() {
        let tmp = Tmp::new("ew-ui-record");
        let path = tmp.path("s.ewui");
        let record = SessionRecord::create(&path, "0.0.0-test").expect("the record");
        std::fs::create_dir(path.with_extension("ewcmd")).unwrap();
        let shell = ShellModel::new(Mode::Gui, ShellConfig::in_dir(&tmp.path("config"), "0.0.0-test"));
        let mut app = App::new(shell, Box::new(NoPlatform), None, Clock::Frame);
        app.record_session(record);
        assert_eq!(
            app.shell().banner(),
            Some(
                "The recording of the session stopped because the file could not be written. Everything recorded before this is kept."
            )
        );
        app.dispatch_from_window("help.about", &json!({}));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap().lines().count(),
            3,
            "nothing after the head"
        );
        app.shell_mut().shutdown();
    }
}
