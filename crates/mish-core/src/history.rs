// SPDX-License-Identifier: GPL-3.0-only
//! Undo history.
//!
//! The project is a persistent structure: a clone shares everything with the original and
//! costs O(1). Each undo step therefore keeps the project as it was before and after the
//! step. Undo restores the exact earlier state, whatever the command did.

use crate::command::{CmdError, Command};
use crate::project::Project;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// Identifies one continuous user gesture (a drag). Commands applied with the same
/// gesture id, one after another, become a single undo step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Gesture(pub u64);

impl Gesture {
    /// The id of a new gesture. No other gesture has it: neither one from another part of
    /// the program, nor one of an earlier run whose journal was replayed, as either would
    /// make two edits one undo step.
    pub fn fresh() -> Gesture {
        static NEXT: OnceLock<AtomicU64> = OnceLock::new();
        let next = NEXT.get_or_init(|| {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            // Microseconds: later runs start above anything an earlier one has used.
            AtomicU64::new(now.map_or(1, |d| d.as_micros() as u64))
        });
        Gesture(next.fetch_add(1, Ordering::Relaxed))
    }
}

/// What happened to a document, in order. The crash journal stores these.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Event {
    Apply {
        cmd: Box<Command>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gesture: Option<Gesture>,
    },
    Undo,
    Redo,
}

#[derive(Clone, Debug)]
struct Step {
    label: String,
    gesture: Option<Gesture>,
    before: Project,
    after: Project,
}

/// A project with its undo history.
#[derive(Clone, Debug)]
pub struct Doc {
    project: Project,
    undo: Vec<Step>,
    redo: Vec<Step>,
    limit: usize,
    events: Vec<Event>,
    /// Bumped on every change, so views can tell that something changed.
    revision: u64,
}

impl Doc {
    pub const DEFAULT_UNDO_LIMIT: usize = 1000;

    pub fn new(project: Project) -> Doc {
        Doc {
            project,
            undo: Vec::new(),
            redo: Vec::new(),
            limit: Doc::DEFAULT_UNDO_LIMIT,
            events: Vec::new(),
            revision: 0,
        }
    }

    pub fn with_undo_limit(mut self, limit: usize) -> Doc {
        self.limit = limit.max(1);
        self
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Apply a command as its own undo step.
    pub fn apply(&mut self, cmd: Command) -> Result<(), CmdError> {
        self.apply_in(cmd, None)
    }

    /// Apply a command as part of a gesture: consecutive commands of one gesture merge.
    pub fn apply_in(&mut self, cmd: Command, gesture: Option<Gesture>) -> Result<(), CmdError> {
        let before = self.project.clone();
        cmd.apply(&mut self.project)?;
        let merge = gesture.is_some()
            && self.redo.is_empty()
            && self.undo.last().is_some_and(|s| s.gesture == gesture);
        match self.undo.last_mut() {
            Some(last) if merge => last.after = self.project.clone(),
            _ => {
                self.undo.push(Step {
                    label: cmd.label(),
                    gesture,
                    before,
                    after: self.project.clone(),
                });
                if self.undo.len() > self.limit {
                    self.undo.remove(0);
                }
            }
        }
        self.redo.clear();
        self.events.push(Event::Apply {
            cmd: Box::new(cmd),
            gesture,
        });
        self.revision += 1;
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }

    /// Labels of the undo steps, oldest first (the History panel).
    pub fn undo_labels(&self) -> impl Iterator<Item = &str> {
        self.undo.iter().map(|s| s.label.as_str())
    }

    pub fn undo(&mut self) -> bool {
        let Some(step) = self.undo.pop() else {
            return false;
        };
        self.project = step.before.clone();
        self.redo.push(step);
        self.events.push(Event::Undo);
        self.revision += 1;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(step) = self.redo.pop() else {
            return false;
        };
        self.project = step.after.clone();
        self.undo.push(step);
        self.events.push(Event::Redo);
        self.revision += 1;
        true
    }

    /// Replay one journal event. Undo and redo with nothing to undo are errors here,
    /// because a journal that asks for them does not belong to this document.
    pub fn replay(&mut self, ev: Event) -> Result<(), CmdError> {
        match ev {
            Event::Apply { cmd, gesture } => self.apply_in(*cmd, gesture),
            Event::Undo if self.undo() => Ok(()),
            Event::Redo if self.redo() => Ok(()),
            _ => Err(CmdError::Invalid(
                "journal asks to undo or redo past the history".into(),
            )),
        }
    }

    /// Events since the last call, for the crash journal.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
}
