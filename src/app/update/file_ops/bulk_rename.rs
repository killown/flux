use crate::app::state::FluxApp;
use crate::domain::model::{
    AppMsg, FileOp, FileOpsMsg, NavigationMsg, RenameItem, RenameStep, WindowMsg,
};
use crate::i18n::{ntr, tr};
use adw::prelude::*;
use relm4::prelude::*;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

type Pairs = Vec<(PathBuf, PathBuf)>;

impl FluxApp {
    /// Opens the rename window for the selection. Returns false when there is only one
    /// file to rename.
    pub(crate) fn prompt_bulk_rename(
        &mut self,
        clicked: Option<&PathBuf>,
        sender: &AsyncComponentSender<Self>,
    ) -> bool {
        crate::hit!("prompt_bulk_rename");
        let mut paths = self.get_selection();
        // A content search lists a file once for every match.
        let mut seen = std::collections::HashSet::new();
        paths.retain(|path| seen.insert(path.clone()));
        if paths.len() < 2 || clicked.is_some_and(|path| !paths.contains(path)) {
            return false;
        }
        let items: Vec<RenameItem> = paths
            .iter()
            .filter(|path| path.is_absolute())
            .filter_map(|path| {
                let meta = path.symlink_metadata().ok()?;
                Some(RenameItem {
                    path: path.clone(),
                    is_dir: path.is_dir(),
                    modified: meta.mtime(),
                })
            })
            .collect();
        if items.len() < paths.len() {
            sender.input(AppMsg::Window(WindowMsg::ShowToast(tr(
                "Only files on disk can be renamed together",
            ))));
            return true;
        }
        let sender = sender.clone();
        crate::ui::dialog::bulk_rename::show_bulk_rename_dialog(
            self.root_window.as_ref().map(|w| w.upcast_ref()),
            items,
            self.config.ai.clone(),
            move |mut pairs| {
                // What is inside a folder goes before the folder itself.
                pairs.sort_by_key(|(from, _)| std::cmp::Reverse(from.components().count()));
                sender.input(AppMsg::FileOps(FileOpsMsg::BulkRename {
                    pairs,
                    step: RenameStep::Do,
                }));
            },
        );
        true
    }

    /// `pairs` are always the old and the new paths, also when `step` goes back.
    pub(crate) fn bulk_rename(
        &mut self,
        pairs: Pairs,
        step: RenameStep,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("bulk_rename");
        let (db, sender) = (self.state_db.clone(), sender.clone());
        relm4::spawn_blocking(move || {
            let moves = moves_of(&pairs, step);
            let error = match crate::infra::bulk_rename::rename_all(&moves) {
                Ok(()) => {
                    for (from, to) in &moves {
                        let _ = db.rename_path(from, to);
                    }
                    None
                }
                Err(e) => Some(e.to_string()),
            };
            sender.input(AppMsg::FileOps(FileOpsMsg::BulkRenamed {
                pairs,
                step,
                error,
            }));
        });
    }

    pub(crate) fn handle_bulk_renamed(
        &mut self,
        pairs: Pairs,
        step: RenameStep,
        error: Option<String>,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_bulk_renamed");
        let toast = |text: String| sender.input(AppMsg::Window(WindowMsg::ShowToast(text)));
        if let Some(error) = error {
            match step {
                RenameStep::Do => {}
                RenameStep::Undo => self
                    .file_op_history
                    .push_undo_again(FileOp::BulkRename(pairs)),
                RenameStep::Redo => self.file_op_history.push_redo(FileOp::BulkRename(pairs)),
            }
            toast(format!("{}: {error}", tr("Nothing was renamed")));
        } else {
            let mut icons_changed = false;
            for (from, to) in moves_of(&pairs, step) {
                let (old, new) = (from.to_string_lossy(), to.to_string_lossy());
                for icons in [
                    &mut self.config.ui.file_icons,
                    &mut self.config.ui.folder_icons,
                ] {
                    icons_changed |= crate::infra::db::rekey_path_prefix(icons, &old, &new);
                }
                self.shelf_item_moved(&from, &to, sender);
            }
            if icons_changed {
                crate::utils::save_config(&self.config);
            }
            let count = pairs.len() as u64;
            match step {
                RenameStep::Do => {
                    let text = ntr("1 file renamed", "{} files renamed", count);
                    toast(text.replace("{}", &count.to_string()));
                    self.file_op_history.push_undo(FileOp::BulkRename(pairs));
                }
                RenameStep::Undo => self.file_op_history.push_redo(FileOp::BulkRename(pairs)),
                RenameStep::Redo => self
                    .file_op_history
                    .push_undo_again(FileOp::BulkRename(pairs)),
            }
        }
        sender.input(AppMsg::Navigation(NavigationMsg::Refresh));
    }
}

/// Going back starts with what was renamed last.
fn moves_of(pairs: &Pairs, step: RenameStep) -> Pairs {
    if step == RenameStep::Undo {
        let back = pairs.iter().rev();
        back.map(|(old, new)| (new.clone(), old.clone())).collect()
    } else {
        pairs.clone()
    }
}
