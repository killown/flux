//! Two folders side by side in one tab.
//!
//! The focused side is the tab itself, so the rest of the app only knows the active
//! tab. The other side is parked in [`TabState::other`] with everything it needs to
//! keep loading and watching its folder.

use super::pane::place_divider;
use super::state::TabState;
use crate::app::state::{FluxApp, PendingPick};
use crate::domain::model::{
    AppMsg, ArchiveMsg, FileOpsMsg, GitFileStatus, GitMsg, LoadingMsg, SavedSide, SearchMsg,
    ThumbnailsMsg, ViewMode, WindowMsg,
};
use crate::i18n::tr;
use crate::infra::thumbnails::ThumbnailTaskManager;
use gtk::gio;
use gtk::prelude::*;
use relm4::prelude::*;
use std::collections::{HashMap, HashSet};
use std::mem::swap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// The side of a split tab that does not have the focus.
#[derive(Debug)]
pub struct Side {
    pub tab: TabState,
    /// Where the divider is, in percent of the width.
    pub percent: i32,
    /// What the listing was loaded with, to notice a changed setting.
    options: ListOptions,
    load_id: Arc<AtomicU64>,
    monitor: Option<gio::FileMonitor>,
    pending_thumbnails: HashSet<u32>,
    thumbnails: Arc<ThumbnailTaskManager>,
    pending_pick: Option<PendingPick>,
    is_loading: bool,
    locked: bool,
    icon_size: i32,
    list_icon_size: i32,
    mime: Option<String>,
    mime_from_space: bool,
    search: Option<gio::Cancellable>,
    searched: bool,
    git_dir: PathBuf,
    git_status: HashMap<PathBuf, GitFileStatus>,
    in_repo: bool,
}

/// Settings that decide which files a listing has.
#[derive(Debug, Clone, PartialEq)]
struct ListOptions {
    hidden: bool,
    archives_as_folders: bool,
    extensions: Option<Vec<String>>,
    mode: crate::domain::model::FilterMode,
}

impl Drop for Side {
    fn drop(&mut self) {
        self.load_id.fetch_add(1, Ordering::SeqCst);
        if let Some(monitor) = &self.monitor {
            monitor.cancel();
        }
        if let Some(search) = &self.search {
            search.cancel();
        }
    }
}

impl FluxApp {
    fn list_options(&self) -> ListOptions {
        ListOptions {
            hidden: self.show_hidden,
            archives_as_folders: self.config.ui.archives_as_folders,
            extensions: self.filters.extension.clone(),
            mode: self.filters.mode,
        }
    }

    fn new_side(&self, tab: TabState, percent: i32) -> Box<Side> {
        Box::new(Side {
            // Every side counts in its own range, so a load id tells whose load it is.
            load_id: Arc::new(AtomicU64::new(tab.id << 32)),
            tab,
            percent,
            options: self.list_options(),
            monitor: None,
            pending_thumbnails: HashSet::new(),
            thumbnails: Arc::default(),
            pending_pick: None,
            is_loading: false,
            locked: false,
            icon_size: self.current_icon_size,
            list_icon_size: self.current_list_icon_size,
            mime: None,
            mime_from_space: false,
            search: None,
            searched: false,
            git_dir: PathBuf::new(),
            git_status: HashMap::new(),
            in_repo: false,
        })
    }

    /// Exchanges the active tab with `side`. Returns whether what is active now still
    /// has to load its folder.
    fn trade_sides(&mut self, side: &mut Side) -> bool {
        self.save_active_tab();
        swap(&mut self.tabs[self.active_tab_index], &mut side.tab);
        swap(&mut self.load_id, &mut side.load_id);
        swap(&mut self.directory_monitor, &mut side.monitor);
        swap(&mut self.pending_thumbnails, &mut side.pending_thumbnails);
        swap(&mut self.thumbnail_manager, &mut side.thumbnails);
        swap(&mut self.pending_pick, &mut side.pending_pick);
        swap(&mut self.is_loading, &mut side.is_loading);
        swap(&mut self.archive.locked, &mut side.locked);
        swap(&mut self.current_icon_size, &mut side.icon_size);
        swap(&mut self.current_list_icon_size, &mut side.list_icon_size);
        swap(&mut self.filters.mime, &mut side.mime);
        swap(&mut self.filters.mime_from_space, &mut side.mime_from_space);
        swap(&mut self.search.cancellable, &mut side.search);
        swap(&mut self.search.last_was_advanced, &mut side.searched);
        swap(&mut self.git.status_dir, &mut side.git_dir);
        swap(&mut self.git.status_map, &mut side.git_status);
        swap(&mut self.git.in_repo, &mut side.in_repo);
        self.restore_active_tab()
    }

    /// Runs `f` as if the parked side of the tab at `index` were the active tab.
    pub(crate) fn on_parked_side(&mut self, index: usize, f: impl FnOnce(&mut Self)) {
        let Some(mut side) = self.tabs.get_mut(index).and_then(|tab| tab.other.take()) else {
            return;
        };
        self.trade_sides(&mut side);
        let outer = std::mem::replace(&mut self.background, true);
        f(self);
        self.background = outer;
        self.trade_sides(&mut side);
        self.tabs[index].other = Some(side);
    }

    fn parked(&self) -> impl Iterator<Item = (usize, &Side)> {
        let sides = self.tabs.iter().enumerate();
        sides.filter_map(|(i, tab)| Some((i, tab.other.as_deref()?)))
    }

    /// The tab whose parked side `message` is for, if it is for one.
    pub(crate) fn parked_side_for(&self, message: &AppMsg) -> Option<usize> {
        self.parked().next()?;
        if let AppMsg::Thumbnails(ThumbnailsMsg::UpdateVisibleThumbnailsViewport {
            tab_id, ..
        }) = message
        {
            let found = self.parked().find(|(_, side)| side.tab.id == *tab_id);
            return found.map(|(i, _)| i);
        }
        let id = load_id_of(message)?;
        let mut sides = self.parked();
        let found = sides.find(|(_, side)| side.load_id.load(Ordering::SeqCst) == id);
        found.map(|(i, _)| i)
    }

    pub(crate) fn is_parked(&self, tab_id: Option<u64>) -> bool {
        tab_id.is_some_and(|id| self.parked().any(|(_, side)| side.tab.id == id))
    }

    /// Whether a load, active or parked, still has this id.
    pub(crate) fn is_current_load(&self, id: u64) -> bool {
        self.load_id.load(Ordering::SeqCst) == id
            || self
                .parked()
                .any(|(_, side)| side.load_id.load(Ordering::SeqCst) == id)
    }

    /// The tab or parked side with this id.
    pub(crate) fn view_mut(&mut self, id: u64) -> Option<&mut TabState> {
        self.tabs.iter_mut().find_map(|tab| {
            if tab.id == id {
                return Some(tab);
            }
            let side = tab.other.as_deref_mut()?;
            (side.tab.id == id).then_some(&mut side.tab)
        })
    }

    /// Hands a change in a watched folder to the parked sides that show the folder.
    /// Returns whether the active tab should look at it too.
    pub(crate) fn update_parked_file(
        &mut self,
        message: &AppMsg,
        sender: &AsyncComponentSender<Self>,
    ) -> bool {
        let (AppMsg::FileOps(FileOpsMsg::FileChanged(path))
        | AppMsg::FileOps(FileOpsMsg::FileDeleted(path))) = message
        else {
            return true;
        };
        let Some(dir) = path.parent() else {
            return true;
        };
        let shown_in: Vec<usize> = self
            .parked()
            .filter(|(_, side)| same_folder(&side.tab.current_path, dir))
            .map(|(i, _)| i)
            .collect();
        if shown_in.is_empty() {
            return true;
        }
        for index in shown_in {
            self.on_parked_side(index, |app| app.dispatch(message.clone(), sender));
        }
        same_folder(&self.current_path, dir)
    }

    pub(crate) fn handle_toggle_split(&mut self, sender: &AsyncComponentSender<Self>) {
        crate::hit!("handle_toggle_split");
        if self.tabs[self.active_tab_index].other.is_some() {
            self.close_other_side();
            return;
        }
        self.next_tab_id += 1;
        let mut tab = TabState::new(
            self.next_tab_id,
            self.current_path.clone(),
            self.chosen_view_mode(),
            self.sort_by,
        );
        tab.sort_ascending = self.sort_ascending;
        tab.recent_stack = self.recent_stack.clone();
        self.add_side(self.active_tab_index, tab, 50, true, sender);
        self.focus_other_side(sender);
    }

    /// Adds `tab` as the parked side of the tab at `index`.
    fn add_side(
        &mut self,
        index: usize,
        mut tab: TabState,
        percent: i32,
        on_right: bool,
        sender: &AsyncComponentSender<Self>,
    ) {
        self.wire_tab_signals(&mut tab, sender);
        let page = self.tabs[index].page.clone();
        tab.page = page.clone();
        if on_right {
            page.set_end_child(Some(&tab.pane.root));
        } else {
            page.set_start_child(gtk::Widget::NONE);
            page.set_end_child(Some(&self.tabs[index].pane.root));
            page.set_start_child(Some(&tab.pane.root));
        }
        place_divider(&page, percent);
        self.tabs[index].other = Some(self.new_side(tab, percent));
    }

    /// Adds the side saved with the tab at `index`. It loads once the tab is shown.
    pub(super) fn restore_side(
        &mut self,
        index: usize,
        saved: SavedSide,
        default_mode: ViewMode,
        sender: &AsyncComponentSender<Self>,
    ) {
        self.next_tab_id += 1;
        let mut tab = TabState::new(
            self.next_tab_id,
            saved.path,
            saved.mode.unwrap_or(default_mode),
            self.config.ui.default_sort,
        );
        tab.selected = saved.selected;
        self.add_side(index, tab, saved.percent, saved.on_right, sender);
    }

    /// Loads the parked side of the active tab if it was never shown.
    pub(super) fn load_parked_side(&mut self, sender: &AsyncComponentSender<Self>) {
        let index = self.active_tab_index;
        let other = self.tabs[index].other.as_deref();
        if other.is_some_and(|side| !side.tab.is_initialized) {
            self.on_parked_side(index, |app| {
                app.pick_saved_selection();
                app.load_path(app.current_path.clone(), sender);
            });
        }
    }

    pub(crate) fn focus_other_side(&mut self, sender: &AsyncComponentSender<Self>) {
        crate::hit!("focus_other_side");
        let index = self.active_tab_index;
        let Some(mut side) = self.tabs[index].other.take() else {
            return;
        };
        let needs_load = self.trade_sides(&mut side);
        self.tabs[index].other = Some(side);
        self.sync_split(sender);
        self.show_active_tab(needs_load, sender);
        if self.current_path.is_dir() {
            let _ = std::env::set_current_dir(&self.current_path);
        }
        self.focus_active_side();
    }

    pub(crate) fn focus_active_side(&self) {
        let tab = &self.tabs[self.active_tab_index];
        let focus = tab.page.root().and_then(|root| root.focus());
        if !focus.is_some_and(|widget| widget.is_ancestor(&tab.pane.root)) {
            tab.files.view.grab_focus();
        }
    }

    pub(crate) fn handle_focus_side(&mut self, id: u64, sender: &AsyncComponentSender<Self>) {
        let other = self.tabs[self.active_tab_index].other.as_deref();
        if other.is_some_and(|side| side.tab.id == id) {
            self.focus_other_side(sender);
        }
    }

    pub(crate) fn handle_close_side(&mut self, id: u64, sender: &AsyncComponentSender<Self>) {
        if self.tabs[self.active_tab_index].id == id {
            self.focus_other_side(sender);
        }
        self.close_other_side();
    }

    /// Ends the split and keeps the focused side.
    fn close_other_side(&mut self) {
        let index = self.active_tab_index;
        let tab = &mut self.tabs[index];
        if tab.other.take().is_none() {
            return;
        }
        tab.pane.hide_split();
        let kept: &gtk::Widget = tab.pane.root.upcast_ref();
        if tab.page.start_child().as_ref() == Some(kept) {
            tab.page.set_end_child(gtk::Widget::NONE);
        } else {
            let scroll = tab.scroller.vadjustment().value();
            tab.page.set_start_child(gtk::Widget::NONE);
            tab.page.set_end_child(gtk::Widget::NONE);
            tab.page.set_start_child(Some(kept));
            let scroller = tab.scroller.clone();
            gtk::glib::idle_add_local_once(move || scroller.vadjustment().set_value(scroll));
        }
        tab.files.view.grab_focus();
        self.tab_view.nth_page(index as i32).set_title(&tab.title);
    }

    /// Brings the path bars and the tab titles up to date, and reloads a parked side
    /// when a setting changed what it should list.
    pub(crate) fn sync_split(&mut self, sender: &AsyncComponentSender<Self>) {
        let options = self.list_options();
        for index in 0..self.tabs.len() {
            let tab = &mut self.tabs[index];
            let Some(side) = tab.other.as_deref_mut() else {
                continue;
            };
            let path = if index == self.active_tab_index {
                &self.current_path
            } else {
                &tab.current_path
            };
            tab.pane.show_split(path, true);
            side.tab.pane.show_split(&side.tab.current_path, false);

            let (this, that) = (folder_name(path), folder_name(&side.tab.current_path));
            let title = if side_is_right(&tab.page, &side.tab) {
                format!("{this} | {that}")
            } else {
                format!("{that} | {this}")
            };
            let page = self.tab_view.nth_page(index as i32);
            if page.title() != title {
                page.set_title(&title);
            }

            let width = tab.page.width();
            if width > 0 && tab.page.is_position_set() {
                side.percent =
                    (f64::from(tab.page.position()) * 100.0 / f64::from(width)).round() as i32;
            }

            if side.options != options && side.tab.is_initialized {
                side.options = options.clone();
                self.on_parked_side(index, |app| app.handle_refresh_path(sender));
            }
        }
    }

    /// Reloads the parked side when nothing watches its folder.
    pub(crate) fn refresh_unwatched_side(&mut self, sender: &AsyncComponentSender<Self>) {
        let index = self.active_tab_index;
        let other = self.tabs[index].other.as_deref();
        if other.is_some_and(|side| side.tab.is_initialized && side.monitor.is_none()) {
            self.on_parked_side(index, |app| app.handle_refresh_path(sender));
        }
    }

    /// The parked side of the active tab.
    pub(crate) fn other_side(&self) -> Option<&TabState> {
        let tab = self.tabs.get(self.active_tab_index)?;
        tab.other.as_deref().map(|side| &side.tab)
    }

    /// The parked side of a tab as it is saved for the next session.
    pub(crate) fn saved_side(tab: &TabState) -> Option<SavedSide> {
        let side = tab.other.as_deref()?;
        Some(SavedSide {
            path: side.tab.current_path.clone(),
            mode: Some(side.tab.chosen_view_mode()),
            selected: side.tab.selected.clone(),
            percent: side.percent,
            on_right: side_is_right(&tab.page, &side.tab),
        })
    }

    /// Margins that keep a message for the active side off the other one.
    pub(crate) fn side_margins(&self) -> (i32, i32) {
        let Some(tab) = self.tabs.get(self.active_tab_index) else {
            return (0, 0);
        };
        match tab.other.as_deref() {
            None => (0, 0),
            Some(side) if side_is_right(&tab.page, &side.tab) => {
                (0, (tab.page.width() - tab.page.position()).max(0))
            }
            Some(_) => (tab.page.position(), 0),
        }
    }

    pub(crate) fn send_to_other_side(
        &mut self,
        is_cut: bool,
        sources: Option<Vec<PathBuf>>,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("send_to_other_side");
        let toast = |text: String| sender.input(AppMsg::Window(WindowMsg::ShowToast(text)));
        let Some(dest) = self.other_side().map(|tab| tab.current_path.clone()) else {
            return toast(tr("Split the tab first"));
        };
        let sources = sources.unwrap_or_else(|| self.get_selection());
        if sources.is_empty() {
            return toast(tr("Select the files to send to the other side"));
        }
        if !dest.is_dir() || !sources.iter().all(|path| path.is_absolute()) {
            return toast(tr("This only works between folders on disk"));
        }
        if same_folder(&dest, &self.current_path) {
            return toast(tr("Both sides show the same folder"));
        }
        self.transfer_to_folder(sources, dest, is_cut, sender);
    }
}

fn side_is_right(page: &gtk::Paned, side: &TabState) -> bool {
    page.end_child().as_ref() == Some(side.pane.root.upcast_ref())
}

pub(crate) fn folder_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// The load a result belongs to.
fn load_id_of(message: &AppMsg) -> Option<u64> {
    match message {
        AppMsg::Loading(
            LoadingMsg::ShowLoadingSpinner(load_id)
            | LoadingMsg::FolderLoaded { load_id, .. }
            | LoadingMsg::FolderLoadedChunk { load_id, .. }
            | LoadingMsg::FolderLoadedFinish { load_id },
        )
        | AppMsg::Archive(
            ArchiveMsg::ArchiveLoaded { load_id, .. }
            | ArchiveMsg::ArchiveLocksProbed { load_id, .. },
        )
        | AppMsg::Git(GitMsg::GitStatusReady { load_id, .. }) => Some(*load_id),
        AppMsg::Search(
            SearchMsg::ContentSearchResult { session, .. }
            | SearchMsg::ContentSearchDone { session }
            | SearchMsg::ExtensionSearchBatch { session, .. },
        ) => Some(*session),
        _ => None,
    }
}
