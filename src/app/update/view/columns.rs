//! Column view: keeps the columns around the grid in step with the current
//! folder and the selection.

use crate::app::state::{FluxApp, PendingPick, TypeAhead};
use crate::domain::model::{ActionsMsg, AppMsg, ViewMode};
use crate::infra::loader::ColumnOptions;
use crate::ui::columns::{ColumnRow, StripLayout};
use crate::ui::FileItem;
use gtk::glib;
use gtk::prelude::*;
use relm4::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A pause this long starts a new name when typing in a column.
const TYPE_AHEAD_RESET: Duration = Duration::from_millis(1000);

/// Above this a side column just loads from disk.
const MAX_REMEMBERED: u32 = 2000;

/// Lets the folder monitor report what a command did before the folder is read again.
const SETTLE: Duration = Duration::from_millis(150);

impl FluxApp {
    pub fn view_mode(&self) -> ViewMode {
        if self.is_column_mode {
            ViewMode::Columns
        } else if self.is_list_mode {
            ViewMode::List
        } else {
            ViewMode::Grid
        }
    }

    /// Search results, archives and remote folders have no parent columns, they
    /// show as a plain list.
    fn wants_columns(&self) -> bool {
        self.is_column_mode
            && self.current_path.is_absolute()
            && !self.search.saved_layout
            && !self.search.content_searching
    }

    pub fn columns_shown(&self) -> bool {
        self.tabs
            .get(self.active_tab_index)
            .is_some_and(|tab| tab.columns.is_shown())
    }

    fn with_strip(&mut self, f: impl FnOnce(&mut crate::ui::columns::ColumnStrip, &StripLayout)) {
        let index = self.active_tab_index;
        if index >= self.tabs.len() {
            return;
        }
        let mut tab = std::mem::take(&mut self.tabs);
        let options = |dir: &Path| self.column_options(dir);
        let layout = StripLayout {
            width: self.config.ui.column_width,
            icon_size: self.current_list_icon_size,
            dnd: !self.config.ui.disable_drag_and_drop,
            thumb_permits: self
                .thumbnail_manager
                .get_semaphore(self.config.ui.thumbnail_threads.max(1)),
            options: &options,
        };
        f(&mut tab[index].columns, &layout);
        self.tabs = tab;
    }

    fn column_options(&self, dir: &Path) -> ColumnOptions {
        let order = self.folder_order(dir);
        let ui = &self.config.ui;
        ColumnOptions {
            sort: order.sort,
            ascending: order.ascending,
            folders_first: order.folders_first,
            show_hidden: self.show_hidden,
            hidden_extensions: ui.hidden_extensions.clone(),
            folder_icons: ui.folder_icons.clone(),
            file_icons: ui.file_icons.clone(),
        }
    }

    pub(crate) fn sync_columns(&mut self) {
        crate::hit!("sync_columns");
        let wanted = self.wants_columns();
        FileItem::set_column_rows(wanted);
        let dir = self.current_path.clone();
        self.with_strip(|strip, layout| {
            if wanted {
                strip.show(&dir, layout);
            } else {
                strip.hide();
            }
        });
    }

    /// Keeps the rows of the active column before the grid is emptied.
    pub(crate) fn remember_column(&mut self) {
        if !self.columns_shown() || !self.filter.is_empty() {
            return;
        }
        let tab = &mut self.tabs[self.active_tab_index];
        let n = tab.files.len();
        if n == 0 || n > MAX_REMEMBERED {
            return;
        }
        let mut thumbs = HashMap::new();
        let rows: Vec<ColumnRow> = (0..n)
            .filter_map(|i| tab.files.get(i))
            .map(|wrapper| {
                let item = wrapper.borrow();
                if let Some(texture) = &item.thumbnail {
                    thumbs.insert(item.path.clone(), texture.clone());
                }
                ColumnRow {
                    path: item.path.clone(),
                    label: item.display_label.clone(),
                    is_dir: item.is_dir,
                    icon: item.icon.clone(),
                }
            })
            .collect();
        if let Some(dir) = rows.first().and_then(|row| row.path.parent()) {
            let dir = dir.to_path_buf();
            tab.columns.remember(&dir, rows, thumbs);
        }
    }

    /// Fills the column right of the active one from the selection.
    pub(crate) fn sync_column_child(&mut self) {
        if !self.columns_shown() {
            return;
        }
        // The preview panel already shows what the right column would.
        let selection = if self.panels.preview.visible {
            Vec::new()
        } else {
            self.get_selection_with_meta()
        };
        let (path, is_dir) = match selection.as_slice() {
            [(path, is_dir)] => (path.clone(), *is_dir),
            // Many tools replace the file, it is gone for a moment.
            [] if self.file_is_coming_back() => return,
            _ => {
                self.with_strip(|strip, _| strip.clear_child());
                return;
            }
        };
        if is_dir {
            self.with_strip(|strip, layout| strip.show_folder(&path, layout));
            return;
        }
        let item = self.column_item(&path);
        self.with_strip(|strip, _| match item {
            Some(item) => strip.show_file(&item),
            None => strip.clear_child(),
        });
    }

    fn file_is_coming_back(&self) -> bool {
        let picked = self.pending_pick.as_ref().and_then(|p| p.item.as_ref());
        [self.file_action.as_ref(), picked]
            .into_iter()
            .flatten()
            .any(|path| self.column_item(path).is_none())
    }

    fn column_item(&self, path: &Path) -> Option<FileItem> {
        let files = &self.tabs[self.active_tab_index].files;
        (0..files.len())
            .filter_map(|i| files.get(i))
            .find(|wrapper| wrapper.borrow().path == path)
            .map(|wrapper| wrapper.borrow().clone())
    }

    /// Runs an action of the info column.
    pub fn handle_file_action(
        &mut self,
        path: PathBuf,
        command: String,
        no_command_dialog: bool,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_file_action");
        self.active_item_path = Some(path.clone());
        self.active_item_line = 0;
        let before = stamp(&path);
        let Some(job) = self.handle_execute_command_with(command, Some(no_command_dialog), sender)
        else {
            return;
        };
        self.file_action = Some(path.clone());
        let sender = sender.clone();
        relm4::spawn(async move {
            let _ = job.await;
            tokio::time::sleep(SETTLE).await;
            let changed = stamp(&path) != before;
            sender.input(AppMsg::Actions(ActionsMsg::FileActionDone {
                path,
                changed,
            }));
        });
    }

    pub fn handle_file_action_done(
        &mut self,
        path: PathBuf,
        changed: bool,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_file_action_done");
        if self.file_action.as_ref() == Some(&path) {
            self.file_action = None;
        }
        if !changed || path.parent() != Some(self.current_path.as_path()) {
            return;
        }
        self.preview.cache.clear();
        self.evict_folder_cache(&path);
        let selection = self.get_selection_with_meta();
        if selection.is_empty() || matches!(selection.as_slice(), [(only, _)] if *only == path) {
            self.pending_pick = Some(PendingPick::new(Some(path), false));
        }
        self.with_strip(|strip, _| strip.expire_file());
        self.handle_refresh_path(sender);
    }

    pub fn handle_column_pick(
        &mut self,
        dir: PathBuf,
        item: Option<PathBuf>,
        menu: bool,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_column_pick");
        self.pick_in_column(dir, PendingPick::new(item, menu), sender);
    }

    fn pick_in_column(
        &mut self,
        dir: PathBuf,
        pick: PendingPick,
        sender: &AsyncComponentSender<Self>,
    ) {
        if dir != self.current_path {
            self.stop_video_preview();
            self.handle_navigate(dir.clone(), sender);
            if self.current_path != dir {
                return;
            }
            self.pending_pick = Some(pick);
            return;
        }
        self.pending_pick = Some(pick);
        self.resolve_pending_pick(true);
    }

    pub fn handle_column_step(&mut self, delta: i32, sender: &AsyncComponentSender<Self>) {
        crate::hit!("handle_column_step");
        // A held key can repeat faster than the folder loads.
        if !self.columns_shown() || self.pending_pick.is_some() {
            return;
        }
        if delta < 0 {
            let current = self.current_path.clone();
            if let Some(parent) = current.parent().map(Path::to_path_buf) {
                self.pick_in_column(parent, PendingPick::new(Some(current), false), sender);
            }
            return;
        }
        match self.get_selection_with_meta().as_slice() {
            [] => {
                let dir = self.current_path.clone();
                self.pick_in_column(dir, PendingPick::first(), sender);
            }
            [(dir, true)] => {
                let first = self.tabs[self.active_tab_index].columns.child_first();
                // Finder also stays put on an empty folder.
                if first != Some(None) {
                    self.pick_in_column(dir.clone(), PendingPick::first(), sender);
                }
            }
            _ => {}
        }
    }

    /// Selects the item a column click or key asked for once it is in the grid.
    /// `last` is true when no more items are coming.
    pub(crate) fn resolve_pending_pick(&mut self, last: bool) {
        let Some(mut pick) = self.pending_pick.take() else {
            return;
        };
        let files = &self.tabs[self.active_tab_index].files;
        let found = (pick.scanned..files.len()).find(|&i| {
            pick.first
                || files
                    .get(i)
                    .is_some_and(|w| Some(&w.borrow().path) == pick.item.as_ref())
        });
        match found {
            Some(position) => self.select_in_column(position, pick.menu),
            None if last && self.background => {}
            None if last => {
                // Nothing to select, but the arrow keys still belong here.
                files.view.grab_focus();
            }
            None => {
                pick.scanned = files.len();
                self.pending_pick = Some(pick);
            }
        }
    }

    fn select_in_column(&mut self, position: u32, menu: bool) {
        let view = self.tabs[self.active_tab_index].files.view.clone();
        if let Some(model) = view.model() {
            model.select_item(position, true);
        }
        let path = self.get_selected_path();
        let background = self.background;
        // The grid has no rows to focus until its next layout pass.
        glib::idle_add_local_once(move || {
            if position >= view.model().map_or(0, |m| m.n_items()) {
                return;
            }
            if background {
                view.scroll_to(position, gtk::ListScrollFlags::NONE, None);
                return;
            }
            view.grab_focus();
            view.scroll_to(position, gtk::ListScrollFlags::FOCUS, None);
            if menu {
                glib::timeout_add_local_once(Duration::from_millis(50), move || {
                    open_menu_on(&view, path);
                });
            }
        });
    }

    /// Typing in a column jumps to the first name that starts with the letters.
    pub(crate) fn handle_column_type(&mut self, c: char) {
        let now = Instant::now();
        let typed = match self.type_ahead.take() {
            Some(state) if now - state.at < TYPE_AHEAD_RESET => state.typed,
            _ => String::new(),
        } + &c.to_lowercase().to_string();

        let files = &self.tabs[self.active_tab_index].files;
        let found = (0..files.len()).find(|&i| {
            files
                .get(i)
                .is_some_and(|w| w.borrow().name.to_lowercase().starts_with(&typed))
        });
        self.type_ahead = Some(TypeAhead { typed, at: now });
        if let Some(position) = found {
            self.select_in_column(position, false);
        }
    }

    pub fn handle_column_resized(&mut self, width: i32) {
        self.config.ui.column_width = width;
        let config = self.config.clone();
        relm4::spawn_blocking(move || crate::utils::save_config_quiet(&config));
    }
}

/// Changes whenever the file is written or replaced.
fn stamp(path: &Path) -> Option<(u64, u64, i64, i64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.ino(), meta.size(), meta.mtime(), meta.mtime_nsec()))
}

fn open_menu_on(view: &gtk::GridView, path: Option<PathBuf>) {
    let Some(path) = path else {
        return;
    };
    let Some(cell) = super::layout::cell_for(view, &path) else {
        return;
    };
    let (x, y) = crate::utils::helpers::to_popover_space(
        cell.upcast_ref(),
        f64::from(cell.width()) / 2.0,
        f64::from(cell.height()) / 2.0,
    );
    if let Some(sender) = crate::infra::SENDER.get() {
        let _ = sender.send(AppMsg::Actions(ActionsMsg::PrepareContextMenu(
            x,
            y,
            Some(path),
        )));
    }
}
