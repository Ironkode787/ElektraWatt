// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `--stateless`: no keeper and no socket, for agent shells that block loopback or kill detached
//! processes. Every `do` and `look` replays the prelude and the accepted steps in a fresh product, checks that the
//! outcomes repeat, sends the new steps and quits the product with `app.quit` `discard`; the project is saved only by
//! the agent's own `file.save` steps, which the replay repeats. It costs a replay per call and is otherwise equal: the
//! same files, the same transcript, the same score.

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use serde_json::json;

use super::keeper::replay_steps;
use super::run::{Run, parse_script, step_line, write_atomic};
use super::session::{Backend, Lost, Product, Sent, Spawner, Step};

/// The replaying backend of one call.
pub struct Stateless<'a> {
    run: &'a Run,
    spawner: &'a dyn Spawner,
    product: Option<Box<dyn Product>>,
    quit: bool,
}

/// Removes the folder `name` of the run (`work`, `config`): only a direct child of the run folder, never anything else.
fn remove_inside(run: &Run, name: &str) -> Result<()> {
    let path = run.path(name);
    let plain = {
        let mut parts = Path::new(name).components();
        matches!(parts.next(), Some(std::path::Component::Normal(_))) && parts.next().is_none()
    };
    if !plain || path.parent() != Some(run.dir.as_path()) {
        bail!("refusing to delete {} outside the run folder", path.display());
    }
    match std::fs::remove_dir_all(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("deleting {}", path.display())),
    }
}

impl<'a> Stateless<'a> {
    /// A backend for one call; nothing starts until the first step.
    pub fn new(run: &'a Run, spawner: &'a dyn Spawner) -> Stateless<'a> {
        Stateless {
            run,
            spawner,
            product: None,
            quit: false,
        }
    }

    /// Starts a fresh product and replays the prelude and the accepted steps.
    fn begin(&mut self) -> Result<()> {
        remove_inside(self.run, "work")?;
        remove_inside(self.run, "config")?;
        // A check run's project is a copy in `work/`: it goes back with it.
        super::start::reseed_check_project(self.run)?;
        let (mut product, header) = self.spawner.spawn(self.run)?;
        let prelude = parse_script(&std::fs::read_to_string(self.run.path("prelude.uiscript"))?)?;
        let mut all = prelude.clone();
        all.extend(self.run.steps()?);
        let expected = self.run.transcript()?;
        let lines = match replay_steps(product.as_mut(), &all, &expected, Some(&self.run.path("frames"))) {
            Ok(l) => l,
            Err(e) => {
                product.kill();
                return Err(e);
            }
        };
        if expected.is_empty() {
            // The first call: the prelude's lines are the transcript's start.
            let mut text = format!("{header}\n");
            for l in &lines {
                text.push_str(l);
                text.push('\n');
            }
            write_atomic(&self.run.path("transcript.jsonl"), &text)?;
        }
        self.product = Some(product);
        Ok(())
    }
}

impl Backend for Stateless<'_> {
    fn execute(&mut self, step: &Step) -> Result<Sent> {
        if self.product.is_none() {
            self.begin()?;
        }
        let product = self
            .product
            .as_mut()
            .ok_or_else(|| Lost("no product".to_owned()))?;
        let line = product.send(&step.line())?;
        if step.action == "app.quit" {
            self.quit = true;
        }
        Sent::parse(line)
    }

    fn end_call(&mut self) -> Result<Option<i32>> {
        match self.product.take() {
            Some(mut product) => {
                if !self.quit {
                    // The project is saved by the agent's own steps only: the end of a call discards what is left.
                    let _ = product.send(&step_line("app.quit", &json!({"discard": true})));
                }
                product.finish()
            }
            None => Ok(None),
        }
    }

    fn finish(&mut self) -> Result<Option<i32>> {
        match self.product.take() {
            Some(mut product) => product.finish(),
            None => Err(anyhow!("a stateless run has no product to finish")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blind::run::append;
    use crate::blind::session::Diverged;
    use crate::blind::session::fake::FakeSpawner;
    use crate::blind::testkit::check_pair;
    use ew_testdir::Tmp;

    /// A stateless call replays the accepted steps in a fresh product, on the project as the run was given it, sends the
    /// new step and quits; a changed outcome is a divergence.
    #[test]
    fn a_call_replays_the_accepted_steps_and_quits_its_product() {
        let tmp = Tmp::new("stateless");
        let (_drafter, run) = check_pair(&tmp);
        std::fs::create_dir_all(run.path("work")).unwrap();
        // The actions one call sends to a product of its own.
        let call = |action: &str, spawner: &FakeSpawner| -> Result<Vec<String>> {
            std::fs::write(run.path("work/leftover.txt"), "x").unwrap();
            let step = Step {
                action: action.to_owned(),
                params: json!({}),
            };
            let mut backend = Stateless::new(&run, spawner);
            let sent = backend.execute(&step)?;
            assert!(
                run.path("work/project/marker.txt").is_file(),
                "the project is back"
            );
            assert!(!run.path("work/leftover.txt").exists(), "work/ was reset");
            backend.end_call()?;
            append(&run.path("transcript.jsonl"), &format!("{}\n", sent.raw))?;
            append(&run.path("steps.uiscript"), &format!("{}\n", step.line()))?;
            let log = spawner.log.lock().unwrap();
            let actions = log
                .iter()
                .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap());
            Ok(actions
                .map(|v| v["action"].as_str().unwrap().to_owned())
                .collect())
        };
        let first = call("help.about", &FakeSpawner::default()).unwrap();
        assert_eq!(first, ["file.open", "help.about", "app.quit"]);
        assert_eq!(
            run.transcript().unwrap().len(),
            2,
            "the prelude's line and the step's"
        );
        let second = call("change.me", &FakeSpawner::default()).unwrap();
        assert_eq!(second, ["file.open", "help.about", "change.me", "app.quit"]);
        let changed = FakeSpawner {
            change_from: Some(1),
            ..FakeSpawner::default()
        };
        let e = call("help.about", &changed).unwrap_err();
        assert_eq!(e.downcast_ref::<Diverged>().expect("diverged").step, 3);
    }

    #[test]
    fn only_a_direct_child_of_the_run_folder_is_deleted() {
        let tmp = Tmp::new("stateless-rm");
        let run = Run {
            dir: tmp.0.join("run"),
        };
        std::fs::create_dir_all(run.path("work/project")).unwrap();
        for bad in ["..", "work/project", "../run", ""] {
            assert!(remove_inside(&run, bad).is_err(), "{bad:?}");
        }
        assert!(run.path("work/project").exists());
        remove_inside(&run, "work").unwrap();
        assert!(!run.path("work").exists());
        remove_inside(&run, "config").expect("nothing to delete is no error");
    }
}
