use super::{group, page, row};
use crate::domain::model::Config;
use crate::i18n::tr;
use crate::ui::help::format::sc;

pub fn build(config: &Config) -> adw::PreferencesPage {
    let g = group(
        &tr("System & View Shortcuts"),
        vec![
            row(
                &tr("Rename selected item"),
                &sc(config, |s| s.rename.clone(), "F2"),
            ),
            row(
                &tr("Toggle folders first in current directory"),
                &sc(config, |s| s.toggle_folders_first.clone(), "F3"),
            ),
            row(
                &tr("Toggle embedded terminal (bottom pane, sidebar, or full window - see Settings → Terminal)"),
                "F4",
            ),
            row(
                &tr("Refresh current directory"),
                &sc(config, |s| s.refresh.clone(), "F5"),
            ),
            row(
                &tr("Toggle header bar"),
                &sc(config, |s| s.toggle_header.clone(), "F6"),
            ),
            row(&tr("Toggle status bar"), "F7"),
            row(&tr("Toggle sidebar"), "F8"),
            row(&tr("Toggle wide preview"), "F11"),
            row(&tr("Toggle properties panel"), "F12"),
            row(&tr("Resize grid items"), "Ctrl + Scroll"),
            row(&tr("Open folder in new tab"), "Middle Click"),
            row(&tr("Open folder in new window"), "Ctrl + Middle Click"),
            row(
                &tr("Toggle hidden files"),
                &sc(config, |s| s.toggle_hidden.clone(), "Ctrl + H"),
            ),
            row(&tr("Cycle folder/file filter"), "Ctrl + Shift + E"),
            row(&tr("Toggle filter bar"), "Ctrl + Shift + F"),
            row(
                &tr("Move selected items to trash"),
                &sc(config, |s| s.delete.clone(), "Delete"),
            ),
            row(
                &tr("Put selected items on the shelf"),
                &sc(config, |s| s.add_to_shelf.clone(), "Ctrl + Shift + B"),
            ),
            row(
                &tr("Split the tab into two sides"),
                &sc(config, |s| s.toggle_split.clone(), "Ctrl + \\"),
            ),
            row(
                &tr("Copy selected items to the other side"),
                &sc(config, |s| s.copy_to_other_side.clone(), "Shift + F5"),
            ),
            row(
                &tr("Move selected items to the other side"),
                &sc(config, |s| s.move_to_other_side.clone(), "Shift + F6"),
            ),
            row(&tr("Undo file operation"), "Ctrl + Z"),
            row(&tr("Redo file operation"), "Ctrl + Shift + Z / Ctrl + Y"),
            row(
                &tr("Copy absolute path of selected items"),
                &sc(config, |s| s.copy_path.clone(), "Ctrl + Shift + C"),
            ),
            row(
                &tr("Create symbolic link from clipboard paths"),
                &sc(config, |s| s.create_symlink.clone(), "Ctrl + Shift + V"),
            ),
            row(
                &tr("Create hard link from clipboard paths"),
                &sc(
                    config,
                    |s| s.create_hardlink.clone(),
                    "Ctrl + Alt + Shift + V",
                ),
            ),
            row(&tr("Open memory debug profiler"), "Ctrl + Shift + F7"),
        ],
    );

    page(&tr("System & View"), "flux-view-grid-symbolic", vec![g])
}
