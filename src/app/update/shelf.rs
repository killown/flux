//! The shelf: collect files from any folder, then place them together.

use crate::app::state::FluxApp;
use crate::domain::model::{AppMsg, ShelfMsg, WindowMsg};
use crate::i18n::tr;
use gtk::gio;
use gtk::prelude::*;
use relm4::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn handle(
    app: &mut FluxApp,
    msg: AppMsg,
    sender: &AsyncComponentSender<FluxApp>,
) -> Result<(), AppMsg> {
    let AppMsg::Shelf(msg) = msg else {
        return Err(msg);
    };
    crate::hit!("shelf::handle");
    match msg {
        ShelfMsg::AddSelection => {
            let paths = app.get_selection();
            if paths.is_empty() {
                app.shelf_toast(tr("Select files to put on the shelf"), sender);
            }
            app.add_to_shelf(paths, sender);
        }
        ShelfMsg::Add(paths) => app.add_to_shelf(paths, sender),
        ShelfMsg::Remove(path) => {
            let changed = app.shelf.remove(&[path]);
            app.shelf_changed(changed, sender);
        }
        ShelfMsg::Clear => {
            let changed = app.shelf.clear();
            app.shelf_changed(changed, sender);
        }
        ShelfMsg::Place { is_cut } => app.place_shelf(is_cut, sender),
        ShelfMsg::Dragging(on) => {
            app.shelf.dragging = on;
            if !on {
                app.check_shelf(sender);
            }
        }
        ShelfMsg::Checked {
            revision,
            gone,
            size,
        } => {
            if revision != app.shelf.revision() {
                return Ok(());
            }
            if app.shelf.remove(&gone) {
                app.shelf_changed(true, sender);
            } else {
                app.shelf_bar.set_size(size);
            }
        }
    }
    Ok(())
}

impl FluxApp {
    fn add_to_shelf(&mut self, paths: Vec<PathBuf>, sender: &AsyncComponentSender<Self>) {
        let (paths, virtual_ones): (Vec<_>, Vec<_>) =
            paths.into_iter().partition(|path| path.is_absolute());
        if !virtual_ones.is_empty() {
            self.shelf_toast(tr("Only files on disk can go on the shelf"), sender);
        }
        let changed = self.shelf.add(paths);
        self.shelf_changed(changed, sender);
    }

    fn place_shelf(&mut self, is_cut: bool, sender: &AsyncComponentSender<Self>) {
        let dir = self.current_path.clone();
        let in_archive = dir
            .to_string_lossy()
            .starts_with(crate::infra::archive::ARCHIVE_URI);
        if !in_archive && !(dir.is_absolute() && dir.is_dir()) {
            self.shelf_toast(tr("Open a folder to place the files in"), sender);
            return;
        }
        let target = dir.canonicalize().unwrap_or(dir);

        // Nothing to do for what is already in this folder.
        let (here, away): (Vec<_>, Vec<_>) = self
            .shelf
            .items()
            .iter()
            .cloned()
            .partition(|item| parent_is(item, &target));
        if is_cut {
            let changed = self.shelf.remove(&here);
            self.shelf_changed(changed, sender);
        }
        if away.is_empty() {
            self.shelf_toast(tr("The files are already in this folder"), sender);
            return;
        }
        self.shelf.place_in(is_cut.then_some(target));
        let uris = away
            .iter()
            .map(|path| gio::File::for_path(path).uri().to_string())
            .collect();
        self.perform_paste(uris, is_cut, sender.clone());
    }

    /// Drops the whole shelf on `dest`.
    pub(crate) fn drop_shelf(
        &mut self,
        paths: Vec<PathBuf>,
        dest: PathBuf,
        sender: &AsyncComponentSender<Self>,
    ) {
        let dest = dest.canonicalize().unwrap_or(dest);
        self.shelf.place_in(Some(dest.clone()));
        self.handle_move_files_to_target(paths, dest, sender);
    }

    /// Something was moved or renamed, by the shelf or not.
    pub(crate) fn shelf_item_moved(
        &mut self,
        old: &Path,
        new: &Path,
        sender: &AsyncComponentSender<Self>,
    ) {
        // Moves can report the real path while the shelf has one through a symlink.
        let known = self.shelf.items().iter().find(|item| {
            item.file_name() == old.file_name()
                && item.as_path() != old
                && old.parent().is_some_and(|dir| parent_is(item, dir))
        });
        let old = known.cloned().unwrap_or_else(|| old.to_path_buf());
        let changed = self.shelf.moved(&old, new);
        self.shelf_changed(changed, sender);
    }

    fn shelf_changed(&mut self, changed: bool, sender: &AsyncComponentSender<Self>) {
        if !changed {
            return;
        }
        self.shelf_bar.set_items(self.shelf.items());
        if let Err(e) = self.state_db.save_shelf(self.shelf.items()) {
            eprintln!("[flux] Failed to save the shelf: {e}");
        }
        self.check_shelf(sender);
    }

    /// Looks the items up on disk: deleted ones leave the shelf, the rest is summed up.
    pub(crate) fn check_shelf(&self, sender: &AsyncComponentSender<Self>) {
        if self.shelf.items().is_empty() {
            return;
        }
        let (items, revision) = (self.shelf.items().to_vec(), self.shelf.revision());
        let sender = sender.clone();
        relm4::spawn_blocking(move || {
            let mut gone = Vec::new();
            let mut size = Some(0);
            for item in items {
                match item.symlink_metadata() {
                    Ok(meta) if meta.is_dir() => size = None,
                    Ok(meta) => size = size.map(|sum| sum + meta.len()),
                    // A drive that is not mounted right now keeps its files on the shelf.
                    Err(_) if item.parent().is_some_and(Path::is_dir) => gone.push(item),
                    Err(_) => size = None,
                }
            }
            sender.input(AppMsg::Shelf(ShelfMsg::Checked {
                revision,
                gone,
                size,
            }));
        });
    }

    fn shelf_toast(&self, text: String, sender: &AsyncComponentSender<Self>) {
        sender.input(AppMsg::Window(WindowMsg::ShowToast(text)));
    }
}

fn parent_is(item: &Path, dir: &Path) -> bool {
    item.parent().is_some_and(|parent| {
        parent == dir || parent.canonicalize().is_ok_and(|parent| parent == dir)
    })
}
