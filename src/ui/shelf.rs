//! The bar under the grid that shows the shelf. It is hidden while the shelf is empty and
//! nothing is being dragged.

use crate::domain::model::{AppMsg, ShelfMsg};
use crate::i18n::{ntr, tr};
use crate::ui::columns::Thumbs;
use crate::ui::components::multi_drag_provider;
use crate::utils::icon::get_icon_for_path;
use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::Semaphore;

const STACK_SIZE: usize = 4;
const LIST_HEIGHT: i32 = 280;

/// Handle to the bar. Cheap to clone.
#[derive(Clone)]
pub struct ShelfBar(Rc<Inner>);

impl std::fmt::Debug for ShelfBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ShelfBar({} items)", self.0.items.borrow().len())
    }
}

struct Inner {
    root: gtk::Revealer,
    stack: gtk::Box,
    hint: gtk::Image,
    title: gtk::Label,
    subtitle: gtk::Label,
    buttons: gtk::Box,
    expand: gtk::ToggleButton,
    list_revealer: gtk::Revealer,
    list: gtk::Box,
    items: RefCell<Vec<PathBuf>>,
    size: Cell<Option<u64>>,
    /// Files are being dragged over the window.
    offered: Cell<bool>,
    stack_thumbs: Rc<Thumbs>,
    list_thumbs: Rc<Thumbs>,
}

fn send(msg: ShelfMsg) {
    if let Some(sender) = crate::infra::SENDER.get() {
        let _ = sender.send(AppMsg::Shelf(msg));
    }
}

impl ShelfBar {
    pub fn build() -> Self {
        let stack = gtk::Box::builder()
            .valign(gtk::Align::Center)
            .css_classes(["flux-shelf-stack"])
            .build();
        let hint = gtk::Image::from_icon_name("flux-browser-download-symbolic");
        hint.set_pixel_size(20);
        let line = |class: &str| {
            gtk::Label::builder()
                .xalign(0.0)
                .ellipsize(pango::EllipsizeMode::End)
                .css_classes([class])
                .build()
        };
        let (title, subtitle) = (line("heading"), line("dim-label"));
        let text = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .hexpand(true)
            .build();
        text.append(&title);
        text.append(&subtitle);

        let move_here = text_button(&tr("Move here"), || ShelfMsg::Place { is_cut: true });
        move_here.add_css_class("suggested-action");
        let copy_here = text_button(&tr("Copy here"), || ShelfMsg::Place { is_cut: false });
        let expand = gtk::ToggleButton::builder()
            .icon_name("flux-go-up-symbolic")
            .tooltip_text(tr("Show the files"))
            .css_classes(["flat"])
            .build();
        let clear = icon_button(&tr("Empty the shelf"), || ShelfMsg::Clear);
        let buttons = gtk::Box::builder()
            .spacing(6)
            .valign(gtk::Align::Center)
            .build();
        for button in [
            move_here.upcast_ref::<gtk::Widget>(),
            copy_here.upcast_ref(),
            expand.upcast_ref(),
            clear.upcast_ref(),
        ] {
            buttons.append(button);
        }

        let row = gtk::Box::builder().spacing(12).build();
        // The files are dragged out from here, the buttons stay clickable.
        let handle = gtk::Box::builder().spacing(12).hexpand(true).build();
        handle.append(&stack);
        handle.append(&hint);
        handle.append(&text);
        row.append(&handle);
        row.append(&buttons);

        let list = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["flux-shelf-list"])
            .build();
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(LIST_HEIGHT)
            .child(&list)
            .build();
        let list_revealer = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideUp)
            .child(&scroller)
            .build();

        let bar = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["flux-shelf"])
            .build();
        bar.append(&list_revealer);
        bar.append(&row);
        let root = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideUp)
            .child(&bar)
            .build();

        let permits = Arc::new(Semaphore::new(2));
        let inner = Rc::new(Inner {
            root,
            stack,
            hint,
            title,
            subtitle,
            buttons,
            expand,
            list_revealer,
            list,
            items: RefCell::default(),
            size: Cell::new(None),
            offered: Cell::new(false),
            stack_thumbs: Thumbs::new(permits.clone()),
            list_thumbs: Thumbs::new(permits),
        });

        inner.expand.connect_toggled({
            let inner = Rc::downgrade(&inner);
            move |_| {
                if let Some(inner) = inner.upgrade() {
                    inner.sync_list();
                }
            }
        });
        if !crate::utils::config_snapshot().ui.disable_drag_and_drop {
            bar.add_controller(drop_target(&inner));
            handle.add_controller(drag_source(&inner));
        }
        inner.sync();
        Self(inner)
    }

    /// Puts the bar at the end of `area` and shows it while files are dragged over `area`.
    pub fn attach(&self, area: &gtk::Box) {
        area.append(&self.0.root);
        if crate::utils::config_snapshot().ui.disable_drag_and_drop {
            return;
        }
        let motion = gtk::DropControllerMotion::new();
        motion.connect_enter({
            let inner = Rc::downgrade(&self.0);
            move |motion, _, _| {
                if let (Some(inner), true) = (inner.upgrade(), carries_files(motion)) {
                    inner.offered.set(true);
                    inner.sync();
                }
            }
        });
        motion.connect_leave({
            let inner = Rc::downgrade(&self.0);
            move |_| {
                if let Some(inner) = inner.upgrade() {
                    inner.drag_over();
                }
            }
        });
        area.add_controller(motion);

        // A drop elsewhere in `area` does not count as leaving it. Plain motion only
        // comes back once the drag is over.
        let motion = gtk::EventControllerMotion::new();
        motion.set_propagation_phase(gtk::PropagationPhase::Capture);
        motion.connect_motion({
            let inner = Rc::downgrade(&self.0);
            move |_, _, _| {
                if let Some(inner) = inner.upgrade() {
                    inner.drag_over();
                }
            }
        });
        area.add_controller(motion);
    }

    pub fn drag_over(&self) {
        self.0.drag_over();
    }

    pub fn set_items(&self, items: &[PathBuf]) {
        self.0.items.replace(items.to_vec());
        self.0.size.set(None);
        self.0.fill_stack();
        self.0.sync();
        self.0.sync_list();
    }

    pub fn set_size(&self, size: Option<u64>) {
        self.0.size.set(size);
        self.0.sync();
    }
}

impl Inner {
    fn drag_over(&self) {
        if self.offered.replace(false) {
            self.sync();
        }
    }

    fn sync(&self) {
        let items = self.items.borrow();
        let empty = items.is_empty();
        self.stack.set_visible(!empty);
        self.hint.set_visible(empty);
        self.buttons.set_visible(!empty);
        self.subtitle.set_visible(!empty);
        if empty {
            // Keeps its last text while it slides away.
            if self.offered.get() {
                self.title
                    .set_label(&tr("Drop here to keep files on the shelf"));
            }
            self.expand.set_active(false);
        } else {
            let count = ntr("1 item", "{} items", items.len() as u64);
            self.title.set_label(&format!(
                "{} · {}",
                tr("Shelf"),
                count.replace("{}", &items.len().to_string())
            ));
            let folders: HashSet<_> = items.iter().filter_map(|item| item.parent()).collect();
            let mut from = ntr("From 1 folder", "From {} folders", folders.len() as u64)
                .replace("{}", &folders.len().to_string());
            if let Some(size) = self.size.get() {
                from = format!("{from} · {}", glib::format_size(size));
            }
            self.subtitle.set_label(&from);
        }
        self.root.set_reveal_child(!empty || self.offered.get());
    }

    fn fill_stack(&self) {
        clear(&self.stack);
        for path in self.items.borrow().iter().take(STACK_SIZE) {
            self.stack.append(&picture(path, 36, &self.stack_thumbs));
        }
    }

    /// The list is only built while it is open.
    fn sync_list(&self) {
        let open = self.expand.is_active();
        self.list_revealer.set_reveal_child(open);
        if !open {
            return;
        }
        clear(&self.list);
        let items = self.items.borrow();
        let mut folders: Vec<&Path> = Vec::new();
        for folder in items.iter().filter_map(|item| item.parent()) {
            if !folders.contains(&folder) {
                folders.push(folder);
            }
        }
        for folder in folders {
            self.list.append(
                &gtk::Label::builder()
                    .label(short_path(folder))
                    .xalign(0.0)
                    .ellipsize(pango::EllipsizeMode::Start)
                    .css_classes(["dim-label", "caption", "flux-shelf-folder"])
                    .build(),
            );
            for item in items.iter().filter(|item| item.parent() == Some(folder)) {
                self.list.append(&self.list_row(item));
            }
        }
    }

    fn list_row(&self, path: &Path) -> gtk::Box {
        let row = gtk::Box::builder()
            .spacing(10)
            .css_classes(["flux-shelf-row"])
            .build();
        row.append(&picture(path, 28, &self.list_thumbs));
        row.append(
            &gtk::Label::builder()
                .label(path.file_name().unwrap_or_default().to_string_lossy())
                .xalign(0.0)
                .hexpand(true)
                .ellipsize(pango::EllipsizeMode::Middle)
                .build(),
        );
        let path = path.to_path_buf();
        row.append(&icon_button(&tr("Take off the shelf"), move || {
            ShelfMsg::Remove(path.clone())
        }));
        row
    }
}

fn picture(path: &Path, size: i32, thumbs: &Rc<Thumbs>) -> gtk::Image {
    let is_dir = path.is_dir();
    let image = gtk::Image::from_gicon(&get_icon_for_path(path, is_dir));
    image.set_pixel_size(size);
    if !is_dir {
        thumbs.bind(path, &image);
    }
    image
}

fn text_button(label: &str, msg: impl Fn() -> ShelfMsg + 'static) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.connect_clicked(move |_| send(msg()));
    button
}

fn icon_button(tooltip: &str, msg: impl Fn() -> ShelfMsg + 'static) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name("flux-window-close-symbolic")
        .tooltip_text(tooltip)
        .css_classes(["flat"])
        .build();
    button.connect_clicked(move |_| send(msg()));
    button
}

fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn short_path(path: &Path) -> String {
    dirs::home_dir()
        .and_then(|home| {
            path.strip_prefix(home)
                .ok()
                .map(|rest| Path::new("~").join(rest))
        })
        .unwrap_or_else(|| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

fn carries_files(motion: &gtk::DropControllerMotion) -> bool {
    motion.drop().is_some_and(|drop| {
        let formats = drop.formats();
        formats.contain_mime_type("text/uri-list")
            || formats.contains_type(gdk::FileList::static_type())
            || formats.contains_type(gio::File::static_type())
    })
}

fn drop_target(inner: &Rc<Inner>) -> gtk::DropTarget {
    let target = gtk::DropTarget::new(
        gdk::FileList::static_type(),
        gdk::DragAction::COPY | gdk::DragAction::MOVE,
    );
    target.set_types(&[gdk::FileList::static_type(), gio::File::static_type()]);
    // The files stay where they are, so the source must not think they were moved.
    target.connect_enter(|target, _, _| {
        highlight(target, true);
        gdk::DragAction::COPY
    });
    target.connect_motion(|_, _, _| gdk::DragAction::COPY);
    target.connect_leave(|target| highlight(target, false));
    let inner = Rc::downgrade(inner);
    target.connect_drop(move |target, value, _, _| {
        highlight(target, false);
        let paths: Vec<PathBuf> = if let Ok(list) = value.get::<gdk::FileList>() {
            list.files().iter().filter_map(|f| f.path()).collect()
        } else {
            let file = value.get::<gio::File>().ok();
            file.and_then(|f| f.path()).into_iter().collect()
        };
        if let Some(inner) = inner.upgrade() {
            inner.offered.set(false);
        }
        send(ShelfMsg::Add(paths));
        true
    });
    target
}

fn highlight(target: &gtk::DropTarget, on: bool) {
    if let Some(widget) = target.widget() {
        if on {
            widget.add_css_class("flux-shelf-drop");
        } else {
            widget.remove_css_class("flux-shelf-drop");
        }
    }
}

fn drag_source(inner: &Rc<Inner>) -> gtk::DragSource {
    let drag = gtk::DragSource::builder()
        .actions(gdk::DragAction::COPY | gdk::DragAction::MOVE)
        .build();
    let weak = Rc::downgrade(inner);
    drag.connect_prepare(move |_, _, _| {
        let inner = weak.upgrade()?;
        let items = inner.items.borrow();
        (!items.is_empty()).then(|| multi_drag_provider(&items))
    });
    let weak = Rc::downgrade(inner);
    drag.connect_drag_begin(move |drag, _| {
        if let Some(inner) = weak.upgrade() {
            let icon = gtk::WidgetPaintable::new(Some(&inner.stack));
            drag.set_icon(Some(&icon), 0, 0);
        }
        send(ShelfMsg::Dragging(true));
    });
    drag.connect_drag_end(|_, _, _| send(ShelfMsg::Dragging(false)));
    drag
}
