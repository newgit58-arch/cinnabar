//! Bounded placement and widget-structure history for the native editor.

use super::*;
use std::collections::{HashSet, VecDeque};
use ui::mod_hud::Placement;

const HISTORY_LIMIT: usize = 64;

#[derive(Clone, PartialEq)]
struct Layout {
    cards: Vec<ui::mod_hud::Card>,
    placements: Vec<Placement>,
    hidden: HashSet<String>,
    /// Whether this draft still includes a reset after undo and redo.
    reset: bool,
}

impl Layout {
    /// Captures bounded card structure and placement without cloning native caches.
    fn capture(hud: &Hud, hidden: &HashSet<String>, reset: bool) -> Self {
        Self {
            cards: hud.cards.clone(),
            placements: hud.cards.iter().map(Placement::capture).collect(),
            hidden: hidden.clone(),
            reset,
        }
    }

    /// Restores the saved widget set, preserving live content for IDs that still exist.
    fn restore(&self, hud: &mut Hud, hidden: &mut HashSet<String>) -> bool {
        hidden.clone_from(&self.hidden);
        let current = std::mem::take(&mut hud.cards);
        hud.cards = self
            .cards
            .iter()
            .map(|snapshot| {
                current
                    .iter()
                    .find(|card| card.id == snapshot.id)
                    .cloned()
                    .unwrap_or_else(|| snapshot.clone())
            })
            .collect();
        let mut resized = false;
        for card in &mut hud.cards {
            if let Some(placement) = self.placements.iter().find(|p| p.id == card.id) {
                resized |= card.scale != placement.scale;
                placement.apply_to(card);
            }
        }
        resized
    }
}

pub(super) struct History {
    current: Layout,
    undo: VecDeque<Layout>,
    redo: Vec<Layout>,
}

impl History {
    /// Seeds the first state when the editor opens.
    pub(super) fn new(hud: &Hud, hidden: &HashSet<String>) -> Self {
        Self {
            current: Layout::capture(hud, hidden, false),
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }

    /// Adds one completed edit, discarding redo only when the draft state actually changed.
    pub(super) fn record(&mut self, hud: &Hud, hidden: &HashSet<String>, reset: bool) {
        // Autosave clears outgoing intent; later edits still belong to the reset history point.
        let next = Layout::capture(hud, hidden, reset || self.current.reset);
        if next == self.current {
            return;
        }
        self.undo
            .push_back(std::mem::replace(&mut self.current, next));
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.redo.clear();
    }

    /// Reflows every history point without recording a viewport change as an edit.
    pub(super) fn reflow_factory(
        &mut self,
        geometry: &[ui::mod_hud::Card],
        rebase: impl Fn(&mut Placement),
    ) {
        for layout in std::iter::once(&mut self.current)
            .chain(self.undo.iter_mut())
            .chain(self.redo.iter_mut())
        {
            for card in &mut layout.cards {
                if let Some(next) = geometry.iter().find(|next| next.id == card.id) {
                    card.editor_size = next.editor_size;
                    card.reset_anchor = next.reset_anchor;
                    card.reset_offset = next.reset_offset;
                    card.reset_scale = next.reset_scale;
                }
            }
            for placement in &mut layout.placements {
                rebase(placement);
            }
        }
    }

    /// Reports which direction the toolbar and keyboard may step.
    pub(super) fn available(&self) -> [bool; 2] {
        [!self.undo.is_empty(), !self.redo.is_empty()]
    }

    /// Restores one completed edit without recording the restoration as a new edit.
    fn step(
        &mut self,
        redo: bool,
        hud: &mut Hud,
        hidden: &mut HashSet<String>,
    ) -> Option<(bool, bool)> {
        let next = if redo {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        }?;
        let previous = std::mem::replace(&mut self.current, next);
        if redo {
            self.undo.push_back(previous);
        } else {
            self.redo.push(previous);
        }
        let resized = self.current.restore(hud, hidden);
        self.current = Layout::capture(hud, hidden, self.current.reset);
        Some((resized, self.current.reset))
    }
}

impl HudEditor {
    /// Steps history, drops transient feedback and persists the resulting draft when opted in.
    pub(super) fn step_history(&mut self, redo: bool) {
        self.cancel_pointer_input();
        self.settle_anchor_motion();
        if let Some((resized, reset)) = self.history.step(redo, &mut self.draft, &mut self.hidden) {
            if resized {
                self.catalog = None;
            }
            self.toast = Default::default();
            self.data_dirty = true;
            self.reset = reset;
            self.persist(true);
        }
    }
}

#[cfg(test)]
mod structural_tests {
    use super::*;

    #[test]
    fn undo_and_redo_restore_added_and_removed_widget_membership() {
        let base = ui::mod_hud::Card {
            id: "base".into(),
            ..Default::default()
        };
        let added = ui::mod_hud::Card {
            id: "textbox_text1".into(),
            ..Default::default()
        };
        let mut hud = Hud {
            cards: vec![base],
            ..Hud::default()
        };
        let mut hidden = HashSet::new();
        let mut history = History::new(&hud, &hidden);

        hud.cards.push(added);
        history.record(&hud, &hidden, false);
        history.step(false, &mut hud, &mut hidden).unwrap();
        assert_eq!(
            hud.cards
                .iter()
                .map(|card| card.id.as_str())
                .collect::<Vec<_>>(),
            ["base"]
        );
        history.step(true, &mut hud, &mut hidden).unwrap();
        assert_eq!(
            hud.cards
                .iter()
                .map(|card| card.id.as_str())
                .collect::<Vec<_>>(),
            ["base", "textbox_text1"]
        );

        hud.cards.retain(|card| card.id != "textbox_text1");
        history.record(&hud, &hidden, false);
        history.step(false, &mut hud, &mut hidden).unwrap();
        assert_eq!(
            hud.cards
                .iter()
                .map(|card| card.id.as_str())
                .collect::<Vec<_>>(),
            ["base", "textbox_text1"]
        );
        history.step(true, &mut hud, &mut hidden).unwrap();
        assert_eq!(
            hud.cards
                .iter()
                .map(|card| card.id.as_str())
                .collect::<Vec<_>>(),
            ["base"]
        );
    }

    #[test]
    fn history_restores_hidden_state_without_stale_ids() {
        let card = ui::mod_hud::Card {
            id: "base".into(),
            ..Default::default()
        };
        let mut hud = Hud {
            cards: vec![card],
            ..Hud::default()
        };
        let mut hidden = HashSet::from(["base".to_owned()]);
        let mut history = History::new(&hud, &hidden);
        hidden.clear();
        history.record(&hud, &hidden, false);
        history.step(false, &mut hud, &mut hidden).unwrap();
        assert!(hidden.contains("base"));
        history.step(true, &mut hud, &mut hidden).unwrap();
        assert!(hidden.is_empty());
    }
}
