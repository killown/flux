use crate::domain::model::{AppMsg, QuickListMsg, TabsMsg};
use crate::i18n::markup_tr;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// On both sides while the tab is split.
pub const SPLIT_CLASS: &str = "flux-side";
/// On the side that does not have the focus.
const IDLE_CLASS: &str = "flux-side-idle";

/// One side of a tab: its files, and above them a path bar while the tab is split.
#[derive(Debug, Clone)]
pub struct Pane {
    pub root: gtk::Box,
    bar: gtk::Box,
    label: gtk::Label,
    close: gtk::Button,
    path: Rc<RefCell<PathBuf>>,
}

impl Pane {
    pub fn new(content: &impl IsA<gtk::Widget>) -> Self {
        let label = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::Start)
            .build();
        let close = gtk::Button::builder()
            .icon_name("flux-window-close-symbolic")
            .css_classes(["flat", "circular"])
            .valign(gtk::Align::Center)
            .focusable(false)
            .tooltip_text(markup_tr("Close this side"))
            .build();
        let bar = gtk::Box::builder()
            .css_classes(["flux-side-bar"])
            .spacing(8)
            .visible(false)
            .build();
        bar.append(&gtk::Image::from_icon_name("flux-folder-symbolic"));
        bar.append(&label);
        bar.append(&close);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&bar);
        root.append(content);
        Self {
            root,
            bar,
            label,
            close,
            path: Rc::default(),
        }
    }

    /// Reports clicks and drops on the side `id` while the tab is split.
    pub fn connect(&self, id: u64, send: impl Fn(AppMsg) + Clone + 'static) {
        let click = gtk::GestureClick::builder()
            .button(0)
            .propagation_phase(gtk::PropagationPhase::Capture)
            .build();
        click.connect_pressed({
            let (root, send) = (self.root.downgrade(), send.clone());
            move |_, _, _, _| {
                if root.upgrade().is_some_and(|r| r.has_css_class(IDLE_CLASS)) {
                    send(AppMsg::Tabs(TabsMsg::FocusSide(id)));
                }
            }
        });
        self.root.add_controller(click);

        // GTK looks for the next widget when a reload takes the focused file away.
        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter({
            let (root, send) = (self.root.downgrade(), send.clone());
            move |_| {
                if root.upgrade().is_some_and(|r| r.has_css_class(IDLE_CLASS)) {
                    send(AppMsg::Tabs(TabsMsg::KeepFocus));
                }
            }
        });
        self.root.add_controller(focus);

        self.close.connect_clicked({
            let send = send.clone();
            move |_| send(AppMsg::Tabs(TabsMsg::CloseSide(id)))
        });
        self.root.add_controller(self.drop_target(send));
    }

    /// Moves files dropped anywhere on the side into its folder.
    fn drop_target(&self, send: impl Fn(AppMsg) + 'static) -> gtk::DropTarget {
        let target = gtk::DropTarget::new(
            glib::Type::INVALID,
            gdk::DragAction::COPY | gdk::DragAction::MOVE,
        );
        target.set_types(&[gdk::FileList::static_type(), gio::File::static_type()]);
        target.connect_accept(|target, drop| {
            target
                .widget()
                .is_some_and(|side| side.has_css_class(SPLIT_CLASS))
                && target
                    .formats()
                    .is_some_and(|formats| formats.match_(&drop.formats()))
        });
        let path = self.path.clone();
        target.connect_drop(move |_, value, _, _| {
            let sources: Vec<PathBuf> = if let Ok(list) = value.get::<gdk::FileList>() {
                list.files().iter().filter_map(|f| f.path()).collect()
            } else {
                let file = value.get::<gio::File>().ok().and_then(|f| f.path());
                file.into_iter().collect()
            };
            let destination = path.borrow().clone();
            if sources.is_empty() || !destination.is_dir() {
                return false;
            }
            send(AppMsg::QuickList(QuickListMsg::MoveFilesToTarget {
                sources,
                destination,
            }));
            true
        });
        target
    }

    pub fn show_split(&self, path: &Path, focused: bool) {
        if *self.path.borrow() != path {
            *self.path.borrow_mut() = path.to_path_buf();
        }
        let markup = path_markup(path);
        if self.label.label() != markup {
            self.label.set_markup(&markup);
        }
        if focused {
            self.root.remove_css_class(IDLE_CLASS);
        } else {
            self.root.add_css_class(IDLE_CLASS);
        }
        self.root.add_css_class(SPLIT_CLASS);
        self.bar.set_visible(true);
    }

    pub fn hide_split(&self) {
        self.root.remove_css_class(IDLE_CLASS);
        self.root.remove_css_class(SPLIT_CLASS);
        self.bar.set_visible(false);
    }
}

/// `~ / Photos / <b>Trip</b>`
fn path_markup(path: &Path) -> String {
    let text = path.to_string_lossy();
    let home = std::env::var("HOME").unwrap_or_default();
    let text = match text.strip_prefix(home.as_str()) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            format!("~{rest}")
        }
        _ => text.into_owned(),
    };
    let (parents, name) = match text.trim_end_matches('/').rsplit_once('/') {
        Some((parents, name)) => (format!("{parents}/").replace('/', " / "), name.to_string()),
        None if text.starts_with('/') => (String::new(), "/".to_string()),
        None => (String::new(), text),
    };
    format!(
        "{}<b>{}</b>",
        glib::markup_escape_text(parents.trim_start()),
        glib::markup_escape_text(&name)
    )
}

/// Leaves F6 and F8 to the shortcuts of Flux.
pub fn free_keys(page: &gtk::Paned) {
    page.connect_cycle_child_focus(|page, _| {
        page.stop_signal_emission_by_name("cycle-child-focus");
        false
    });
    page.connect_cycle_handle_focus(|page, _| {
        page.stop_signal_emission_by_name("cycle-handle-focus");
        false
    });
}

/// Puts the divider at `percent` of the width, once there is a width.
pub fn place_divider(page: &gtk::Paned, percent: i32) {
    let place = move |page: &gtk::Paned| page.set_position(page.width() * percent / 100);
    if page.width() > 0 {
        place(page);
        return;
    }
    let handler = Rc::new(RefCell::new(None));
    let id = page.connect_max_position_notify({
        let handler = handler.clone();
        move |page| {
            if page.width() == 0 || page.end_child().is_none() {
                return;
            }
            if let Some(id) = handler.take() {
                page.disconnect(id);
                // Not while the page is being laid out.
                let page = page.clone();
                glib::idle_add_local_once(move || place(&page));
            }
        }
    });
    handler.replace(Some(id));
}

#[cfg(test)]
mod tests {
    use super::path_markup;
    use std::path::Path;

    #[test]
    fn the_folder_name_stands_out() {
        assert_eq!(path_markup(Path::new("/")), "<b>/</b>");
        assert_eq!(path_markup(Path::new("/srv")), "/ <b>srv</b>");
        assert_eq!(
            path_markup(Path::new("/srv/a&b/c")),
            "/ srv / a&amp;b / <b>c</b>"
        );
    }
}
