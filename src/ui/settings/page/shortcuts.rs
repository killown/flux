use super::shortcut_picker::ShortcutPicker;
use crate::domain::model::{AppMsg, Config, SettingsMsg};
use crate::ui::keymap::constants;
use adw::prelude::*;
use relm4::prelude::*;

pub fn build(config: &Config) -> adw::PreferencesPage {
    crate::hit!("build");
    relm4::view! {
        page = adw::PreferencesPage {
            set_title: &crate::i18n::markup_tr("Shortcuts"),
            set_icon_name: Some("flux-org.gnome.Settings-keyboard-symbolic"),

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Navigation"),
                set_description: Some(&crate::i18n::markup_tr("Shortcuts for navigating between directories")),
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Back"),
                    set_subtitle: &crate::i18n::markup_tr("Go to previous directory in history"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.back.clone(),
                        constants::BACK,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("back".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Forward"),
                    set_subtitle: &crate::i18n::markup_tr("Go to next directory in history"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.forward.clone(),
                        constants::FORWARD,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("forward".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Home"),
                    set_subtitle: &crate::i18n::markup_tr("Navigate to user's home directory"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.home.clone(),
                        constants::HOME,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("home".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Root"),
                    set_subtitle: &crate::i18n::markup_tr("Navigate to filesystem root directory"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.root.clone(),
                        constants::ROOT,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("root".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Open"),
                    set_subtitle: &crate::i18n::markup_tr("Open selected file or directory"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.open.clone(),
                        constants::OPEN,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("open".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Cycle By Letter Re-anchor"),
                    set_subtitle: &crate::i18n::markup_tr("Re-anchor the Ctrl+Alt+letter folder jump"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.cycle_by_letter_reanchor.clone(),
                        constants::CYCLE_BY_LETTER_REANCHOR,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("cycle_by_letter_reanchor".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Cycle By Letter Cancel"),
                    set_subtitle: &crate::i18n::markup_tr("Cancel the Ctrl+Alt+letter folder jump"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.cycle_by_letter_cancel.clone(),
                        constants::CYCLE_BY_LETTER_CANCEL,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("cycle_by_letter_cancel".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Focus Pane Left"),
                    set_subtitle: &crate::i18n::markup_tr("Move keyboard focus to the pane on the left"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.focus_pane_left.clone(),
                        constants::FOCUS_PANE_LEFT,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("focus_pane_left".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Focus Pane Right"),
                    set_subtitle: &crate::i18n::markup_tr("Move keyboard focus to the pane on the right"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.focus_pane_right.clone(),
                        constants::FOCUS_PANE_RIGHT,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("focus_pane_right".to_string(), val)));
                            }
                        },
                    ),
                },
            },

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Tabs"),
                set_description: Some(&crate::i18n::markup_tr("Shortcuts for managing browser tabs")),
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("New Tab"),
                    set_subtitle: &crate::i18n::markup_tr("Open a new tab"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.new_tab.clone(),
                        constants::NEW_TAB,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("new_tab".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Close Tab"),
                    set_subtitle: &crate::i18n::markup_tr("Close current tab"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.close_tab.clone(),
                        constants::CLOSE_TAB,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("close_tab".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Next Tab"),
                    set_subtitle: &crate::i18n::markup_tr("Switch to next tab"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.next_tab.clone(),
                        constants::NEXT_TAB,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("next_tab".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Previous Tab"),
                    set_subtitle: &crate::i18n::markup_tr("Switch to previous tab"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.prev_tab.clone(),
                        constants::PREV_TAB,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("prev_tab".to_string(), val)));
                            }
                        },
                    ),
                },
            },

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("File Operations"),
                set_description: Some(&crate::i18n::markup_tr("Shortcuts for managing files")),
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Delete"),
                    set_subtitle: &crate::i18n::markup_tr("Move selected items to trash"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.delete.clone(),
                        constants::DELETE,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("delete".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Rename"),
                    set_subtitle: &crate::i18n::markup_tr("Rename selected item"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.rename.clone(),
                        "F2",
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("rename".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Properties"),
                    set_subtitle: &crate::i18n::markup_tr("Inspect file properties or metadata"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.open_properties.clone(),
                        constants::PROPERTIES,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("open_properties".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Copy Path"),
                    set_subtitle: &crate::i18n::markup_tr("Copy absolute path of selected items to clipboard"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.copy_path.clone(),
                        "<Primary><Shift>c",
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("copy_path".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Create Symbolic Link"),
                    set_subtitle: &crate::i18n::markup_tr("Create symlink from clipboard path"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.create_symlink.clone(),
                        "<Primary><Shift>v",
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("create_symlink".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Create Hard Link"),
                    set_subtitle: &crate::i18n::markup_tr("Create hardlink from clipboard path"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.create_hardlink.clone(),
                        "<Primary><Alt><Shift>v",
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("create_hardlink".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Copy"),
                    set_subtitle: &crate::i18n::markup_tr("Copy selected items to clipboard"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.copy.clone(),
                        constants::COPY,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("copy".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Cut"),
                    set_subtitle: &crate::i18n::markup_tr("Cut selected items to clipboard"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.cut.clone(),
                        constants::CUT,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("cut".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Paste"),
                    set_subtitle: &crate::i18n::markup_tr("Paste items from clipboard"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.paste.clone(),
                        constants::PASTE,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("paste".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Undo"),
                    set_subtitle: &crate::i18n::markup_tr("Undo the last file operation"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.undo.clone(),
                        constants::UNDO,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("undo".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Redo"),
                    set_subtitle: &crate::i18n::markup_tr("Redo the last undone file operation"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.redo.clone(),
                        constants::REDO,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("redo".to_string(), val)));
                            }
                        },
                    ),
                },
            },

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("View & Customization"),
                set_description: Some(&crate::i18n::markup_tr("Shortcuts for controlling the interface")),
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Toggle Header Bar"),
                    set_subtitle: &crate::i18n::markup_tr("Show or hide the top navigation toolbar"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_header.clone(),
                        constants::TOGGLE_HEADER,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_header".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Refresh"),
                    set_subtitle: &crate::i18n::markup_tr("Reload current directory"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.refresh.clone(),
                        constants::REFRESH,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("refresh".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Search"),
                    set_subtitle: &crate::i18n::markup_tr("Focus search/filter bar"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.search.clone(),
                        constants::SEARCH,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("search".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Toggle Hidden"),
                    set_subtitle: &crate::i18n::markup_tr("Show/hide hidden files and folders"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_hidden.clone(),
                        constants::TOGGLE_HIDDEN,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_hidden".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Toggle Folders First"),
                    set_subtitle: &crate::i18n::markup_tr("Toggle folders first placement in current directory"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_folders_first.clone(),
                        constants::TOGGLE_FOLDERS_FIRST,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_folders_first".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Cycle Sort"),
                    set_subtitle: &crate::i18n::markup_tr("Cycle through sorting modes"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.cycle_sort.clone(),
                        constants::CYCLE_SORT,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("cycle_sort".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Toggle Sort Order"),
                    set_subtitle: &crate::i18n::markup_tr("Toggle ascending/descending order"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_sort_order.clone(),
                        constants::TOGGLE_SORT_ORDER,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_sort_order".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Change Icon"),
                    set_subtitle: &crate::i18n::markup_tr("Open icon picker for the current folder"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.change_icon.clone(),
                        constants::CHANGE_ICON,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("change_icon".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Reset Icon"),
                    set_subtitle: &crate::i18n::markup_tr("Reset folder icon to system default"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.reset_icon.clone(),
                        constants::RESET_ICON,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("reset_icon".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Toggle Status Bar"),
                    set_subtitle: &crate::i18n::markup_tr("Show or hide the status bar"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_statusbar.clone(),
                        constants::TOGGLE_STATUSBAR,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_statusbar".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Toggle Sidebar"),
                    set_subtitle: &crate::i18n::markup_tr("Show or hide the sidebar"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_sidebar.clone(),
                        constants::TOGGLE_SIDEBAR,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_sidebar".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Toggle Terminal"),
                    set_subtitle: &crate::i18n::markup_tr("Show or hide the embedded terminal"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_terminal.clone(),
                        constants::TOGGLE_TERMINAL,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_terminal".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Switch View"),
                    set_subtitle: &crate::i18n::markup_tr("Switch between grid, list and column view"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_list_mode.clone(),
                        constants::TOGGLE_LIST_MODE,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_list_mode".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Add to Shelf"),
                    set_subtitle: &crate::i18n::markup_tr("Put the selected files on the shelf"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.add_to_shelf.clone(),
                        constants::ADD_TO_SHELF,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("add_to_shelf".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Split Tab"),
                    set_subtitle: &crate::i18n::markup_tr("Show a second folder next to the first one"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_split.clone(),
                        constants::TOGGLE_SPLIT,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_split".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Copy to Other Side"),
                    set_subtitle: &crate::i18n::markup_tr("Copy the selected files to the other side of a split tab"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.copy_to_other_side.clone(),
                        constants::COPY_TO_OTHER_SIDE,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("copy_to_other_side".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Move to Other Side"),
                    set_subtitle: &crate::i18n::markup_tr("Move the selected files to the other side of a split tab"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.move_to_other_side.clone(),
                        constants::MOVE_TO_OTHER_SIDE,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("move_to_other_side".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Toggle Wide Preview"),
                    set_subtitle: &crate::i18n::markup_tr("Toggle the wide preview layout"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_wide_preview.clone(),
                        constants::TOGGLE_WIDE_PREVIEW,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_wide_preview".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Toggle Filter Bar"),
                    set_subtitle: &crate::i18n::markup_tr("Show or hide the glob-pattern filter bar"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_filter_bar.clone(),
                        constants::TOGGLE_FILTER_BAR,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_filter_bar".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Cycle Filter Mode"),
                    set_subtitle: &crate::i18n::markup_tr("Cycle through the filter modes"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.cycle_filter_mode.clone(),
                        constants::CYCLE_FILTER_MODE,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("cycle_filter_mode".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Filter by MIME Type"),
                    set_subtitle: &crate::i18n::markup_tr("Toggle MIME filter on the selected item"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.filter_by_mime.clone(),
                        constants::FILTER_BY_MIME,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("filter_by_mime".to_string(), val)));
                            }
                        },
                    ),
                },
            },

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Application"),
                set_description: Some(&crate::i18n::markup_tr("Shortcuts for opening preferences and application tools")),
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Settings"),
                    set_subtitle: &crate::i18n::markup_tr("Open preferences window"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.settings.clone(),
                        constants::SETTINGS,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("settings".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Menu Editor"),
                    set_subtitle: &crate::i18n::markup_tr("Open context menu editor"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.menu_editor.clone(),
                        constants::MENU_EDITOR,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("menu_editor".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Quit"),
                    set_subtitle: &crate::i18n::markup_tr("Exit the application"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.quit.clone(),
                        constants::QUIT,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("quit".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Debug Window"),
                    set_subtitle: &crate::i18n::markup_tr("Open the debug window"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.open_debug_window.clone(),
                        constants::OPEN_DEBUG_WINDOW,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("open_debug_window".to_string(), val)));
                            }
                        },
                    ),
                },
            },

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Panels"),
                set_description: Some(&crate::i18n::markup_tr("Shortcuts for toggling side panels")),
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Tag Panel"),
                    set_subtitle: &crate::i18n::markup_tr("Show or hide the tag panel"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_tag_panel.clone(),
                        constants::TOGGLE_TAG_PANEL,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_tag_panel".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Actions Panel"),
                    set_subtitle: &crate::i18n::markup_tr("Show or hide the contextual actions panel"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_actions_panel.clone(),
                        constants::TOGGLE_ACTIONS_PANEL,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_actions_panel".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Connect Panel"),
                    set_subtitle: &crate::i18n::markup_tr("Show or hide the connect-to-server panel"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_connect_panel.clone(),
                        constants::TOGGLE_CONNECT_PANEL,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_connect_panel".to_string(), val)));
                            }
                        },
                    ),
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Location Panel"),
                    set_subtitle: &crate::i18n::markup_tr("Show or hide the location panel"),
                    add_suffix = &ShortcutPicker::new(
                        config.shortcuts.toggle_location_panel.clone(),
                        constants::TOGGLE_LOCATION_PANEL,
                        move |val| {
                            if let Some(s) = crate::infra::SENDER.get() {
                                let _ = s.send(AppMsg::Settings(SettingsMsg::SetShortcut("toggle_location_panel".to_string(), val)));
                            }
                        },
                    ),
                },
            },
        }
    }

    page
}
