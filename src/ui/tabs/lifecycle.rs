use super::state::TabState;
use crate::app::state::FluxApp;
use crate::domain::model::{AppMsg, ThumbnailsMsg};
use gtk::prelude::*;
use relm4::prelude::*;
use std::path::PathBuf;

impl FluxApp {
    pub fn handle_new_tab(
        &mut self,
        target_path: Option<PathBuf>,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_new_tab");
        let path = target_path.unwrap_or_else(|| self.current_path.clone());
        self.next_tab_id += 1;
        let tab_id = self.next_tab_id;

        let mut new_tab = TabState::new(
            tab_id,
            path.clone(),
            self.view_mode(),
            self.config.ui.default_sort,
        );

        new_tab.is_initialized = true;

        self.wire_tab_signals(&mut new_tab, sender);

        let title = new_tab.title.clone();
        let page = self.tab_view.append(&new_tab.columns.root);
        page.set_title(&title);
        unsafe {
            page.set_data("flux_tab_id", tab_id);
        }

        self.tabs.push(new_tab);
        self.active_tab_index = self.tabs.len() - 1;

        if self.tab_view.selected_page().as_ref() != Some(&page) {
            self.tab_view.set_selected_page(&page);
        }

        self.load_path(path, sender);
    }

    pub fn handle_open_tabs(&mut self, targets: Vec<PathBuf>, sender: &AsyncComponentSender<Self>) {
        crate::hit!("handle_open_tabs");
        if targets.is_empty() {
            return;
        }

        let total = targets.len();
        for (i, path) in targets.into_iter().enumerate() {
            let is_last = i == total - 1;
            self.next_tab_id += 1;
            let tab_id = self.next_tab_id;

            let mut new_tab = TabState::new(
                tab_id,
                path.clone(),
                self.view_mode(),
                self.config.ui.default_sort,
            );

            // Background tabs stay uninitialized until selected
            new_tab.is_initialized = is_last;

            self.wire_tab_signals(&mut new_tab, sender);

            let title = new_tab.title.clone();
            let page = self.tab_view.append(&new_tab.columns.root);
            page.set_title(&title);
            unsafe {
                page.set_data("flux_tab_id", tab_id);
            }

            self.tabs.push(new_tab);

            if is_last {
                self.active_tab_index = self.tabs.len() - 1;
                self.tab_view.set_selected_page(&page);
                self.load_path(path, sender);
            }
        }
    }

    /// Startup: restores the tabs saved last session. `paths[0]` is the startup tab,
    /// which is already there, and the rest are added as background tabs that load
    /// when first selected. Selects `active`. Saving is turned on afterwards.
    pub fn handle_restore_session(
        &mut self,
        paths: Vec<PathBuf>,
        active: usize,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_restore_session");
        let mut paths = paths.into_iter();
        if let Some(first) = paths.next() {
            // Tab 0 is the active tab. Its path is kept both in `current_path` and in
            // its TabState, because a switch away copies `current_path` into the tab.
            self.current_path = first.clone();
            self.tabs[0].current_path = first.clone();
            // The startup tab was labelled after the home folder. Relabel it now, so the
            // tab does not show the wrong name until its folder finishes loading.
            let title = first
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| first.to_string_lossy().to_string());
            self.tabs[0].title = title.clone();
            self.tab_view.nth_page(0).set_title(&title);
            if active == 0 {
                self.load_path(first, sender);
            } else {
                self.tabs[0].is_initialized = false;
            }

            for path in paths {
                self.next_tab_id += 1;
                let tab_id = self.next_tab_id;
                let mut new_tab =
                    TabState::new(tab_id, path, self.view_mode(), self.config.ui.default_sort);
                new_tab.is_initialized = false;
                self.wire_tab_signals(&mut new_tab, sender);

                let title = new_tab.title.clone();
                let page = self.tab_view.append(&new_tab.columns.root);
                page.set_title(&title);
                unsafe {
                    page.set_data("flux_tab_id", tab_id);
                }
                self.tabs.push(new_tab);
            }

            if active != 0 && active < self.tabs.len() {
                self.handle_switch_tab(active, sender);
            }
        }
        self.open_tabs_persist = true;
        self.saved_open_tabs = None;
    }

    pub fn handle_switch_tab(&mut self, index: usize, sender: &AsyncComponentSender<Self>) {
        crate::hit!("handle_switch_tab");
        if index >= self.tabs.len() || index == self.active_tab_index {
            return;
        }

        let prev_idx = self.active_tab_index;
        if let Some(prev_tab) = self.tabs.get_mut(prev_idx) {
            prev_tab.current_path = self.current_path.clone();
            prev_tab.history = self.history.clone();
            prev_tab.forward_stack = self.forward_stack.clone();
            prev_tab.recent_stack = self.recent_stack.clone();
            prev_tab.filter = self.filter.clone();
            prev_tab.sort_by = self.sort_by;
            prev_tab.sort_ascending = self.sort_ascending;
            prev_tab.is_list_mode = self.is_list_mode;
            prev_tab.is_column_mode = self.is_column_mode;
            prev_tab.selection_status = self.selection_status.clone();
            prev_tab.scroll_offset = prev_tab.scroller.vadjustment().value();
        }

        self.active_tab_index = index;
        self.pending_pick = None;

        let (target_path, needs_initial_load, thumbs_ready) = {
            let tab = &mut self.tabs[index];
            let needs_load = !tab.is_initialized;
            tab.is_initialized = true;

            self.current_path = tab.current_path.clone();
            self.history = tab.history.clone();
            self.forward_stack = tab.forward_stack.clone();
            self.recent_stack = tab.recent_stack.clone();
            self.filter = tab.filter.clone();
            self.sort_by = tab.sort_by;
            self.sort_ascending = tab.sort_ascending;
            self.is_list_mode = tab.is_list_mode;
            self.is_column_mode = tab.is_column_mode;
            self.selection_status = tab.selection_status.clone();

            (tab.current_path.clone(), needs_load, tab.thumbs_ready)
        };

        // Global menubar mirrors the active tab.
        crate::app::menubar::sync_view_mode(self.view_mode());
        crate::app::menubar::sync_recent_folders(&self.recent_stack);

        // Only update the selected page if it's not already active to avoid recursive notification cycles
        if (index as i32) < self.tab_view.n_pages() {
            let page = self.tab_view.nth_page(index as i32);
            if self.tab_view.selected_page().as_ref() != Some(&page) {
                self.tab_view.set_selected_page(&page);
            }
        }

        self.update_breadcrumbs();
        self.sync_sidebar_selection();

        // If the tab was interrupted or hasn't finished its thumbnails, kick it back into gear!
        if !thumbs_ready {
            let sender_clone = sender.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(50), move || {
                sender_clone.input(AppMsg::Thumbnails(ThumbnailsMsg::CheckVisibleThumbnails));
            });
        }

        if let Some(entry) = self.header_path_entry.upgrade() {
            entry.set_text(&self.current_path.to_string_lossy());
            entry.set_position(entry.text_length() as i32);
        }

        if needs_initial_load {
            self.load_path(target_path, sender);
        } else {
            // Immediately evaluate visible items and trigger pending thumbnail tasks for the active tab
            self.check_visible_thumbnails(sender);
        }
    }

    pub fn handle_close_tab(
        &mut self,
        index_opt: Option<usize>,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_close_tab");
        match index_opt {
            None => {
                if self.tabs.len() <= 1 {
                    let app = gtk::Application::default();
                    if let Some(win) = app.active_window() {
                        win.close();
                    }
                    return;
                }

                if (self.active_tab_index as i32) < self.tab_view.n_pages() {
                    let page = self.tab_view.nth_page(self.active_tab_index as i32);
                    self.tab_view.close_page(&page);
                }
            }

            Some(idx) => {
                if idx < self.tabs.len() {
                    self.tabs.remove(idx);
                }

                let total_tabs = self.tabs.len();
                if total_tabs == 0 {
                    return;
                }

                // AdwTabView already adjusted its selected page.
                // Sync active_tab_index to AdwTabView's actual selected position.
                let current_page_pos = self
                    .tab_view
                    .selected_page()
                    .map(|p| self.tab_view.page_position(&p) as usize)
                    .unwrap_or(0);

                self.active_tab_index = current_page_pos.min(total_tabs.saturating_sub(1));

                let (target_path, needs_initial_load) = {
                    let tab = &mut self.tabs[self.active_tab_index];
                    let needs_load = !tab.is_initialized;
                    tab.is_initialized = true;

                    self.current_path = tab.current_path.clone();
                    self.history = tab.history.clone();
                    self.forward_stack = tab.forward_stack.clone();
                    self.recent_stack = tab.recent_stack.clone();
                    self.filter = tab.filter.clone();
                    self.sort_by = tab.sort_by;
                    self.sort_ascending = tab.sort_ascending;
                    self.is_list_mode = tab.is_list_mode;
                    self.is_column_mode = tab.is_column_mode;
                    self.selection_status = tab.selection_status.clone();

                    (tab.current_path.clone(), needs_load)
                };

                // Global menubar mirrors the active tab.
                crate::app::menubar::sync_view_mode(self.view_mode());
                crate::app::menubar::sync_recent_folders(&self.recent_stack);

                self.update_breadcrumbs();
                self.sync_sidebar_selection();

                if let Some(entry) = self.header_path_entry.upgrade() {
                    entry.set_text(&self.current_path.to_string_lossy());
                    entry.set_position(entry.text_length() as i32);
                }

                if needs_initial_load {
                    self.load_path(target_path, sender);
                }
            }
        }
    }

    /// Restores the `self.tabs` / `tab_view` invariant after the user drags a
    /// tab to a new position. `new_position` is the visual position emitted by
    /// `AdwTabView::page-reordered`.
    pub fn handle_tab_reordered(&mut self, moved_id: u64, new_position: usize) {
        crate::hit!("handle_tab_reordered");
        let Some(old_position) = self.tabs.iter().position(|t| t.id == moved_id) else {
            return;
        };
        if old_position == new_position || new_position >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(old_position);
        self.tabs.insert(new_position, tab);
        self.active_tab_index = new_position;
    }
}
