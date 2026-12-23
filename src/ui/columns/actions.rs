use super::send;
use crate::domain::model::{ActionsMsg, AppMsg, ArchiveMsg, CustomAction, WindowMsg};
use crate::i18n::tr;
use crate::ui::menu::secondary::{
    action_matches_mime, parse_secondary_template, resolve_secondary_menu_template,
};
use crate::ui::panels::actions::split_glyph;
use gtk::gio;
use gtk::prelude::*;
use std::path::{Path, PathBuf};

const MAX_ROWS: usize = 5;

/// A row of the list: an action, or a submenu with its actions.
#[derive(Debug)]
pub enum Entry {
    Action(CustomAction),
    Submenu(String, Vec<CustomAction>),
}

/// The secondary menu for `mime`, in the order of its file. Blocking.
pub fn load(mime: &str) -> Vec<Entry> {
    let actions = resolve_secondary_menu_template(mime)
        .map(|template| parse_secondary_template(&template))
        .unwrap_or_default();
    group(
        actions
            .into_iter()
            // `%l` is the line of a search result.
            .filter(|action| action_matches_mime(action, mime) && !action.command.contains("%l")),
    )
}

fn group(actions: impl Iterator<Item = CustomAction>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for action in actions {
        let Some(name) = action.submenu.clone() else {
            entries.push(Entry::Action(action));
            continue;
        };
        let known = entries.iter_mut().find_map(|entry| match entry {
            Entry::Submenu(submenu, actions) if *submenu == name => Some(actions),
            _ => None,
        });
        match known {
            Some(actions) => actions.push(action),
            None => entries.push(Entry::Submenu(name, vec![action])),
        }
    }
    entries
}

pub fn build(path: &Path, entries: &[Entry]) -> gtk::Widget {
    let list = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .overflow(gtk::Overflow::Hidden)
        .css_classes(["flux-column-actions"])
        .build();
    let shown = if entries.len() > MAX_ROWS {
        MAX_ROWS - 1
    } else {
        entries.len()
    };
    for entry in &entries[..shown] {
        match entry {
            Entry::Action(action) => list.append(&action_row(path, action)),
            Entry::Submenu(name, actions) => list.append(&submenu_row(path, name, actions)),
        }
    }
    if shown < entries.len() {
        list.append(&more_row(path));
    }
    list.upcast()
}

fn action_row(path: &Path, action: &CustomAction) -> gtk::Button {
    let button = gtk::Button::builder()
        .child(&row_content(&action.label, false))
        .focus_on_click(false)
        .build();
    let (path, action) = (path.to_path_buf(), action.clone());
    button.connect_clicked(move |_| run(&path, &action));
    button
}

fn submenu_row(path: &Path, name: &str, actions: &[CustomAction]) -> gtk::MenuButton {
    let menu = gio::Menu::new();
    let group = gio::SimpleActionGroup::new();
    for (i, action) in actions.iter().enumerate() {
        let id = format!("a{i}");
        menu.append(Some(&action.label), Some(&format!("file.{id}")));
        let entry = gio::SimpleAction::new(&id, None);
        let (path, action) = (path.to_path_buf(), action.clone());
        entry.connect_activate(move |_, _| run(&path, &action));
        group.add_action(&entry);
    }
    let button = gtk::MenuButton::builder()
        .child(&row_content(name, true))
        .menu_model(&menu)
        .build();
    button.insert_action_group("file", Some(&group));
    if let Some(popover) = button.popover() {
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::End);
    }
    button
}

/// Opens the whole menu.
fn more_row(path: &Path) -> gtk::Button {
    let button = gtk::Button::builder()
        .child(&row_content(&tr("More…"), false))
        .css_classes(["dim-label"])
        .focus_on_click(false)
        .build();
    let path = path.to_path_buf();
    button.connect_clicked(move |button| {
        let (x, y) = crate::utils::helpers::to_popover_space(
            button.upcast_ref(),
            f64::from(button.width()) / 2.0,
            f64::from(button.height()),
        );
        send(AppMsg::Actions(ActionsMsg::PrepareSecondaryMenu {
            x,
            y,
            path: Some(path.clone()),
        }));
    });
    button
}

fn row_content(label: &str, arrow: bool) -> gtk::Box {
    let (glyph, text) = split_glyph(label);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    if crate::infra::git::is_nerd_font_available() {
        row.append(
            &gtk::Label::builder()
                .label(glyph)
                .css_classes(["flux-action-glyph"])
                .build(),
        );
    }
    row.append(
        &gtk::Label::builder()
            .label(text)
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build(),
    );
    if arrow {
        row.append(&gtk::Label::builder().label("›").opacity(0.5).build());
    }
    row
}

fn run(path: &Path, action: &CustomAction) {
    let path: PathBuf = path.to_path_buf();
    if action.command == "builtin::forget_archive_password" {
        send(AppMsg::Archive(ArchiveMsg::ForgetArchivePassword(path)));
    } else {
        send(AppMsg::Actions(ActionsMsg::ExecuteFileAction {
            path,
            command: action.command.clone(),
            no_command_dialog: action.no_command_dialog,
        }));
    }
    if let Some(toast) = action.toast.clone().filter(|toast| !toast.is_empty()) {
        send(AppMsg::Window(WindowMsg::ShowToast(toast)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(submenu: Option<&str>, label: &str) -> CustomAction {
        CustomAction {
            label: label.into(),
            submenu: submenu.map(Into::into),
            action_name: String::new(),
            command: String::new(),
            mime_types: Vec::new(),
            toast: None,
            no_command_dialog: false,
        }
    }

    #[test]
    fn groups_submenus_where_they_first_appear() {
        let entries = group(
            [
                action(Some("Convert"), "WebP"),
                action(None, "Wallpaper"),
                action(Some("Convert"), "PDF"),
            ]
            .into_iter(),
        );
        let [Entry::Submenu(name, actions), Entry::Action(wallpaper)] = entries.as_slice() else {
            panic!("unexpected order: {entries:?}");
        };
        assert_eq!(name, "Convert");
        assert_eq!(actions.len(), 2);
        assert_eq!(wallpaper.label, "Wallpaper");
    }
}
