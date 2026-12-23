//! Saves the open tabs after each change and restores them at startup.

use crate::app::state::FluxApp;
use crate::domain::model::{AppMsg, SavedSide, SavedTab, TabsMsg};
use std::time::Duration;

const SELECTION_SAVE_DELAY: Duration = Duration::from_millis(500);

impl FluxApp {
    /// The open tabs in tab order and the index of the active tab. The active tab is
    /// read from the live state, which is not copied into `tabs` until the tab is
    /// switched away from.
    pub fn open_tabs_snapshot(&self) -> (Vec<SavedTab>, usize) {
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                let (path, mode) = if i == self.active_tab_index {
                    (&self.current_path, self.chosen_view_mode())
                } else {
                    (&tab.current_path, tab.chosen_view_mode())
                };
                SavedTab {
                    path: path.clone(),
                    mode: Some(mode),
                    selected: tab.selected.clone(),
                    side: Self::saved_side(tab),
                }
            })
            .collect();
        (tabs, self.active_tab_index)
    }

    /// Writes the open tabs to the state DB when they differ from the last write. The
    /// selection and the divider move a lot, so on their own they are written a bit later.
    pub fn persist_open_tabs(&mut self) {
        if !self.open_tabs_persist || !self.config.ui.restore_tabs {
            return;
        }
        let snapshot = self.open_tabs_snapshot();
        match &self.saved_open_tabs {
            Some(saved) if *saved == snapshot => {}
            Some(saved) if only_selection_differs(saved, &snapshot) => {
                if !std::mem::replace(&mut self.open_tabs_save_armed, true) {
                    gtk::glib::timeout_add_local_once(SELECTION_SAVE_DELAY, || {
                        if let Some(sender) = crate::infra::SENDER.get() {
                            let _ = sender.send(AppMsg::Tabs(TabsMsg::SaveOpenTabs));
                        }
                    });
                }
            }
            _ => self.save_open_tabs(),
        }
    }

    /// Writes the open tabs now.
    pub fn save_open_tabs(&mut self) {
        self.open_tabs_save_armed = false;
        if !self.open_tabs_persist || !self.config.ui.restore_tabs {
            return;
        }
        let snapshot = self.open_tabs_snapshot();
        if self.saved_open_tabs.as_ref() == Some(&snapshot) {
            return;
        }
        match self.state_db.save_open_tabs(&snapshot.0, snapshot.1) {
            Ok(()) => self.saved_open_tabs = Some(snapshot),
            Err(e) => eprintln!("[flux] Failed to save open tabs: {e}"),
        }
    }

    /// Notes the selected item of a tab, to select it again on the next start.
    pub fn remember_selection(&mut self, tab_id: Option<u64>) {
        let index = tab_id
            .and_then(|id| self.tabs.iter().position(|tab| tab.id == id))
            .unwrap_or(self.active_tab_index);
        // Until the pick is made the old selection still counts.
        if self.pending_pick.is_some() || !self.tabs.get(index).is_some_and(|t| t.is_initialized) {
            return;
        }
        let selected = self
            .get_selection_with_meta_for_tab(index)
            .into_iter()
            .next()
            .map(|(path, _)| path);
        self.tabs[index].selected = selected;
    }
}

fn only_selection_differs(a: &(Vec<SavedTab>, usize), b: &(Vec<SavedTab>, usize)) -> bool {
    a.1 == b.1
        && a.0.len() == b.0.len()
        && a.0
            .iter()
            .zip(&b.0)
            .all(|(a, b)| a.path == b.path && a.mode == b.mode && same_side(&a.side, &b.side))
}

fn same_side(a: &Option<SavedSide>, b: &Option<SavedSide>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.path == b.path && a.mode == b.mode && a.on_right == b.on_right,
        (a, b) => a.is_none() && b.is_none(),
    }
}
