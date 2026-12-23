//! Undo and redo over every edit of a project. Each step keeps the whole document
//! and its revision id ([`crate::json::revision`], the Online archive's id), so
//! "unsaved changes" means "the current revision is not the one on disk": undoing
//! back to the saved state makes the project clean again, as in Studio.

use serde_json::Value;

use crate::json;

/// Steps kept before the oldest ones are dropped.
pub const DEFAULT_LIMIT: usize = 200;

#[derive(Clone, Debug)]
pub struct Step {
    /// What the step did, for the UI to name it (`"opened"`, `"new"`, `"imported"`,
    /// `"params"`, `"dimension"`, …).
    pub kind: String,
    /// A short detail for the label (a field name, a value), already formatted.
    pub detail: String,
    pub document: Value,
    pub revision: String,
    #[cfg(not(target_family = "wasm"))]
    sequence: u64,
}

/// The step a save captured before an open panel could fold another edit into it.
#[cfg(not(target_family = "wasm"))]
#[derive(Debug)]
pub struct SaveCheckpoint {
    step: Step,
    predecessor: u64,
}

#[derive(Clone, Debug)]
pub struct History {
    steps: Vec<Step>,
    current: usize,
    /// Revision of the file on disk (or of an untouched new project), if any.
    saved: Option<String>,
    limit: usize,
    #[cfg(not(target_family = "wasm"))]
    sequence: u64,
}

impl History {
    /// A history whose first step is `document`. `saved`: the document is already on
    /// disk (opened) or counts as clean (a new, untouched project); imported
    /// projects start unsaved, as in Studio.
    pub fn new(document: Value, kind: &str, detail: &str, saved: bool) -> Self {
        let revision = json::revision(&document);
        Self {
            saved: saved.then(|| revision.clone()),
            steps: vec![Step {
                kind: kind.into(),
                detail: detail.into(),
                document,
                revision,
                #[cfg(not(target_family = "wasm"))]
                sequence: 0,
            }],
            current: 0,
            limit: DEFAULT_LIMIT,
            #[cfg(not(target_family = "wasm"))]
            sequence: 0,
        }
    }

    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit.max(2);
        self
    }

    pub fn document(&self) -> &Value {
        &self.steps[self.current].document
    }

    pub fn revision(&self) -> &str {
        &self.steps[self.current].revision
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn current(&self) -> usize {
        self.current
    }

    pub fn can_undo(&self) -> bool {
        self.current > 0
    }

    pub fn can_redo(&self) -> bool {
        self.current + 1 < self.steps.len()
    }

    /// Record `document` as a new step after the current one, dropping the redo
    /// steps. A document equal to the current one (same revision) adds nothing and
    /// returns false.
    pub fn commit(&mut self, document: Value, kind: &str, detail: &str) -> bool {
        let revision = json::revision(&document);
        if revision == self.steps[self.current].revision {
            return false;
        }
        self.steps.truncate(self.current + 1);
        #[cfg(not(target_family = "wasm"))]
        {
            self.sequence += 1;
        }
        self.steps.push(Step {
            kind: kind.into(),
            detail: detail.into(),
            document,
            revision,
            #[cfg(not(target_family = "wasm"))]
            sequence: self.sequence,
        });
        if self.steps.len() > self.limit {
            let drop = self.steps.len() - self.limit;
            self.steps.drain(..drop);
        }
        self.current = self.steps.len() - 1;
        true
    }

    /// Extend the current gesture without changing the state it undoes to.
    pub fn replace_unsaved_tip(&mut self, document: Value, kind: &str, detail: &str) -> bool {
        if self.can_redo() || !self.can_undo() || !self.dirty() {
            return self.commit(document, kind, detail);
        }
        self.steps.pop();
        self.current -= 1;
        self.commit(document, kind, detail);
        true
    }

    /// Move to step `index` (undo or redo several at once). False when out of range
    /// or already there.
    pub fn go_to(&mut self, index: usize) -> bool {
        if index >= self.steps.len() || index == self.current {
            return false;
        }
        self.current = index;
        true
    }

    pub fn undo(&mut self) -> bool {
        self.can_undo() && self.go_to(self.current - 1)
    }

    pub fn redo(&mut self) -> bool {
        self.can_redo() && self.go_to(self.current + 1)
    }

    /// The current document was written to disk.
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.steps[self.current].revision.clone());
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn save_checkpoint(&self) -> Option<SaveCheckpoint> {
        let predecessor = self.steps.get(self.current.checked_sub(1)?)?;
        Some(SaveCheckpoint {
            step: self.steps[self.current].clone(),
            predecessor: predecessor.sequence,
        })
    }

    /// Reinsert a saved tip folded out by later edits. Return true when the
    /// fold had returned to the predecessor and the caller can resume folding.
    #[cfg(not(target_family = "wasm"))]
    pub fn restore_save_checkpoint(&mut self, checkpoint: SaveCheckpoint) -> bool {
        if self
            .steps
            .iter()
            .any(|step| step.sequence == checkpoint.step.sequence)
        {
            return false;
        }
        let Some(predecessor) = self
            .steps
            .iter()
            .position(|step| step.sequence == checkpoint.predecessor)
        else {
            return false;
        };
        let index = predecessor + 1;
        if self
            .steps
            .get(index)
            .is_some_and(|step| step.revision == checkpoint.step.revision)
        {
            return false;
        }
        let collapsed = index == self.steps.len() && self.current == predecessor;
        if collapsed {
            // Folding B back to the predecessor removed the tip altogether.
            // Keep B current, with the on-disk A immediately before it.
            let mut successor = self.steps[predecessor].clone();
            self.sequence += 1;
            successor.sequence = self.sequence;
            successor.kind.clone_from(&checkpoint.step.kind);
            successor.detail.clear();
            self.steps.push(successor);
            self.current = index;
        }
        self.steps.insert(index, checkpoint.step);
        self.current += usize::from(index <= self.current);
        let excess = self.steps.len().saturating_sub(self.limit);
        self.steps.drain(..excess);
        self.current = self.current.saturating_sub(excess);
        collapsed
    }

    /// A save of the document with `revision` finished (it may have started before
    /// later edits, which then stay unsaved).
    pub fn set_saved(&mut self, revision: String) {
        self.saved = Some(revision);
    }

    /// The current document differs from the one on disk.
    pub fn dirty(&self) -> bool {
        self.saved.as_deref() != Some(self.revision())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn undo_redo_and_saved_state() {
        let mut h = History::new(json!({"reach": 380}), "opened", "", true);
        assert!(!h.dirty() && !h.can_undo());
        assert!(
            !h.commit(json!({"reach": 380.0}), "params", ""),
            "same revision"
        );
        assert!(h.commit(json!({"reach": 390}), "params", "reach"));
        assert!(h.commit(json!({"reach": 400}), "dimension", ""));
        assert!(h.dirty());
        assert!(h.undo() && h.undo());
        assert!(!h.dirty(), "back at the saved revision");
        assert!(h.redo());
        assert_eq!(h.document()["reach"], 390);
        // A new edit drops the redo step.
        assert!(h.commit(json!({"reach": 395}), "params", ""));
        assert_eq!(h.steps().len(), 3);
        assert!(!h.can_redo());
        h.mark_saved();
        assert!(!h.dirty());
        assert!(h.go_to(0) && h.dirty());
    }

    #[test]
    fn replacing_a_gesture_preserves_its_start_and_the_saved_revision() {
        let start = json!({"offset": -10.0});
        let mut history = History::new(start.clone(), "opened", "", true);
        history.commit(json!({"offset": -10.5}), "node", "");
        history.replace_unsaved_tip(json!({"offset": -11.0}), "node", "");
        assert_eq!(history.steps().len(), 2);

        history.replace_unsaved_tip(start.clone(), "node", "");
        assert_eq!(history.steps().len(), 1);
        assert!(!history.dirty() && !history.can_redo());

        history.commit(json!({"offset": -11.0}), "node", "");
        history.mark_saved();
        history.replace_unsaved_tip(json!({"offset": -11.5}), "node", "");
        assert!(history.undo());
        assert_eq!(history.document()["offset"], -11.0);
        assert!(!history.dirty());
    }

    #[test]
    fn imported_projects_start_unsaved_and_old_steps_drop() {
        let mut h = History::new(json!({"n": 0}), "imported", "", false).with_limit(3);
        assert!(h.dirty());
        for n in 1..6 {
            h.commit(json!({"n": n}), "params", "");
        }
        assert_eq!(h.steps().len(), 3);
        assert_eq!(h.current(), 2);
        assert_eq!(h.steps()[0].document["n"], 3);
    }

    #[test]
    fn replacing_the_tip_folds_a_session_and_drops_a_net_zero_one() {
        let mut h = History::new(json!({"a": 0}), "opened", "", true);
        assert!(h.commit(json!({"a": 1}), "rear", "x"));
        assert!(h.replace_unsaved_tip(json!({"a": 2}), "rear", "x · y"));
        assert_eq!(h.steps().len(), 2);
        assert_eq!(h.steps()[1].detail, "x · y");
        // Back to the state before the session: no step is left.
        assert!(h.replace_unsaved_tip(json!({"a": 0}), "rear", "x"));
        assert_eq!(h.steps().len(), 1);
        assert!(!h.dirty());
    }
}
