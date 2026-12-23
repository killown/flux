use super::resize::{edge, Widths};
use super::thumbs::Thumbs;
use super::{note_click, send};
use crate::domain::model::{AppMsg, FileOpsMsg, NavigationMsg, ThumbnailTypes};
use crate::infra::loader::{list_column, ColumnEntry, ColumnOptions};
use crate::ui::components::multi_drag_provider;
use crate::ui::inputs::find_flux_path_ancestor;
use crate::utils::icon::get_icon_for_path;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

/// A burst of file events reloads the column once.
const RELOAD_DELAY: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnRow {
    pub path: PathBuf,
    pub label: String,
    pub is_dir: bool,
    pub icon: gio::Icon,
}

impl From<ColumnEntry> for ColumnRow {
    fn from(entry: ColumnEntry) -> Self {
        let icon = entry
            .custom_icon
            .and_then(|name| gio::Icon::for_string(&name).ok())
            .unwrap_or_else(|| get_icon_for_path(&entry.path, entry.is_dir));
        Self {
            path: entry.path,
            label: entry.label,
            is_dir: entry.is_dir,
            icon,
        }
    }
}

/// The settings that change what a thumbnail looks like.
type ThumbSettings = (bool, i32, ThumbnailTypes);

fn thumb_settings() -> ThumbSettings {
    let (show, size, types, ..) = crate::utils::config::get_thumb_config();
    (show, size, types)
}

struct Inner {
    dir: PathBuf,
    view: gtk::ListView,
    store: gio::ListStore,
    selection: gtk::SingleSelection,
    options: RefCell<ColumnOptions>,
    marked: RefCell<Option<PathBuf>>,
    icon_size: Rc<Cell<i32>>,
    thumbs: Rc<Thumbs>,
    thumb_settings: RefCell<ThumbSettings>,
    generation: Cell<u64>,
    loaded: Cell<bool>,
    monitor: RefCell<Option<gio::FileMonitor>>,
}

/// A folder listing beside the active column.
pub struct ColumnPane {
    pub root: gtk::Box,
    scroller: gtk::ScrolledWindow,
    inner: Rc<Inner>,
}

impl ColumnPane {
    pub fn new(
        dir: &Path,
        options: ColumnOptions,
        icon_size: i32,
        width: i32,
        widths: &Widths,
        dnd: bool,
        thumb_permits: Arc<Semaphore>,
    ) -> Self {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::SingleSelection::builder()
            .model(&store)
            .autoselect(false)
            .can_unselect(true)
            .build();
        let icon_size = Rc::new(Cell::new(icon_size));
        let thumbs = Thumbs::new(thumb_permits);
        let view = gtk::ListView::new(
            Some(selection.clone()),
            Some(row_factory(dir, icon_size.clone(), thumbs.clone(), dnd)),
        );
        // Keyboard focus belongs to the active column.
        view.set_can_focus(false);

        let click = gtk::GestureClick::new();
        click.connect_released({
            let dir = dir.to_path_buf();
            move |click, _, x, y| {
                let row = click
                    .widget()
                    .and_then(|view| view.pick(x, y, gtk::PickFlags::DEFAULT))
                    .and_then(find_flux_path_ancestor);
                if row.is_none() {
                    pick(&dir, None, false);
                }
            }
        });
        view.add_controller(click);
        if dnd {
            let dir = dir.to_path_buf();
            view.add_controller(drop_target(move || Some(dir.clone())));
        }

        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .width_request(width)
            .child(&view)
            .build();
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        root.append(&scroller);
        root.append(&edge(&scroller, widths, {
            let dir = dir.to_path_buf();
            move || dir.clone()
        }));

        let inner = Rc::new(Inner {
            dir: dir.to_path_buf(),
            view,
            store,
            selection,
            options: RefCell::new(options),
            marked: RefCell::new(None),
            icon_size,
            thumbs,
            thumb_settings: RefCell::new(thumb_settings()),
            generation: Cell::new(0),
            loaded: Cell::new(false),
            monitor: RefCell::new(None),
        });
        inner.clone().watch();
        Self {
            root,
            scroller,
            inner,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.inner.dir
    }

    /// Shows rows that are already known while the folder is read again.
    pub fn seed(&self, rows: Vec<ColumnRow>, thumbs: HashMap<PathBuf, gdk::Texture>, scroll: f64) {
        self.inner.thumbs.seed(thumbs);
        self.inner.fill(rows);
        let adjustment = self.scroller.vadjustment();
        adjustment.set_upper(adjustment.upper().max(scroll + adjustment.page_size()));
        adjustment.set_value(scroll);
    }

    pub fn load(&self) {
        self.inner.clone().load();
    }

    /// Highlights the folder that leads to the next column.
    pub fn mark(&self, path: Option<&Path>) {
        *self.inner.marked.borrow_mut() = path.map(Path::to_path_buf);
        self.inner.apply_mark();
    }

    pub fn refresh(&self, options: ColumnOptions, icon_size: i32) {
        let settings = thumb_settings();
        let restyled = self.inner.thumb_settings.replace(settings.clone()) != settings;
        if restyled {
            self.inner.thumbs.clear();
        }
        if self.inner.icon_size.replace(icon_size) != icon_size || restyled {
            let n = self.inner.store.n_items();
            self.inner.store.items_changed(0, n, n);
            self.inner.apply_mark();
        }
        if *self.inner.options.borrow() != options {
            *self.inner.options.borrow_mut() = options;
            self.load();
        }
    }

    /// The first entry, or `None` while the folder is empty or still loading.
    pub fn first(&self) -> Option<PathBuf> {
        row_at(&self.inner.store, 0).map(|row| row.path)
    }

    pub fn is_loaded(&self) -> bool {
        self.inner.loaded.get()
    }
}

impl Drop for ColumnPane {
    fn drop(&mut self) {
        if let Some(monitor) = self.inner.monitor.take() {
            monitor.cancel();
        }
    }
}

impl Inner {
    fn load(self: Rc<Self>) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        let (dir, options) = (self.dir.clone(), self.options.borrow().clone());
        let inner = Rc::downgrade(&self);
        glib::spawn_future_local(async move {
            let listing = gio::spawn_blocking(move || list_column(&dir, &options)).await;
            let Some(inner) = inner.upgrade() else {
                return;
            };
            if let (Ok(entries), true) = (listing, inner.generation.get() == generation) {
                inner.loaded.set(true);
                inner.fill(entries.into_iter().map(ColumnRow::from).collect());
            }
        });
    }

    fn fill(&self, rows: Vec<ColumnRow>) {
        let n = self.store.n_items();
        let same = n as usize == rows.len()
            && rows
                .iter()
                .enumerate()
                .all(|(i, row)| row_at(&self.store, i as u32).as_ref() == Some(row));
        if same {
            return;
        }
        let objects: Vec<_> = rows.into_iter().map(glib::BoxedAnyObject::new).collect();
        self.store.splice(0, n, &objects);
        self.apply_mark();
    }

    fn apply_mark(&self) {
        let marked = self.marked.borrow();
        let position = marked.as_ref().and_then(|path| {
            (0..self.store.n_items())
                .find(|&i| row_at(&self.store, i).is_some_and(|row| row.path == *path))
        });
        self.selection
            .set_selected(position.unwrap_or(gtk::INVALID_LIST_POSITION));
        if let Some(position) = position {
            let view = self.view.clone();
            glib::idle_add_local_once(move || {
                if position < view.model().map_or(0, |m| m.n_items()) {
                    view.scroll_to(position, gtk::ListScrollFlags::NONE, None);
                }
            });
        }
    }

    fn watch(self: Rc<Self>) {
        let Ok(monitor) = gio::File::for_path(&self.dir)
            .monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
        else {
            return;
        };
        let pending = Rc::new(Cell::new(false));
        let inner = Rc::downgrade(&self);
        monitor.connect_changed(move |_, file, other, event| {
            if event == gio::FileMonitorEvent::Changed {
                return;
            }
            if let Some(inner) = inner.upgrade() {
                for path in [Some(file), other]
                    .into_iter()
                    .flatten()
                    .filter_map(|f| f.path())
                {
                    inner.thumbs.forget(&path);
                }
            }
            if pending.replace(true) {
                return;
            }
            let (inner, pending) = (inner.clone(), pending.clone());
            glib::timeout_add_local_once(RELOAD_DELAY, move || {
                pending.set(false);
                if let Some(inner) = inner.upgrade() {
                    inner.load();
                }
            });
        });
        *self.monitor.borrow_mut() = Some(monitor);
    }
}

fn row_at(store: &gio::ListStore, position: u32) -> Option<ColumnRow> {
    let object = store
        .item(position)
        .and_downcast::<glib::BoxedAnyObject>()?;
    let row = object.borrow::<ColumnRow>().clone();
    Some(row)
}

fn row_of(item: &glib::WeakRef<gtk::ListItem>) -> Option<ColumnRow> {
    let object = item
        .upgrade()?
        .item()
        .and_downcast::<glib::BoxedAnyObject>()?;
    let row = object.borrow::<ColumnRow>().clone();
    Some(row)
}

fn pick(dir: &Path, item: Option<PathBuf>, menu: bool) {
    send(AppMsg::Navigation(NavigationMsg::ColumnPick {
        dir: dir.to_path_buf(),
        item,
        menu,
    }));
}

fn icon_of(item: &gtk::ListItem) -> Option<gtk::Image> {
    item.child()?.first_child().and_downcast()
}

fn row_factory(
    dir: &Path,
    icon_size: Rc<Cell<i32>>,
    thumbs: Rc<Thumbs>,
    dnd: bool,
) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    let dir = dir.to_path_buf();

    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["flux-label"])
            .has_tooltip(true)
            .build();
        label.connect_query_tooltip(|label, _, _, _, tooltip| {
            tooltip.set_text(Some(&label.label()));
            label.layout().is_ellipsized()
        });
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.add_css_class("flux-column-row");
        row.append(&gtk::Image::new());
        row.append(&label);
        row.append(
            &gtk::Label::builder()
                .label("›")
                .opacity(0.5)
                .css_classes(["flux-list-info"])
                .build(),
        );
        item.set_child(Some(&row));

        let weak = item.downgrade();
        row.add_controller(row_click(&dir, weak.clone()));
        if dnd {
            row.add_controller(row_drag(weak.clone()));
            row.add_controller(drop_target(move || {
                row_of(&weak).filter(|row| row.is_dir).map(|row| row.path)
            }));
        }
    });

    factory.connect_unbind({
        let thumbs = thumbs.clone();
        move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            if let (Some(row), Some(icon)) = (row_of(&item.downgrade()), icon_of(item)) {
                thumbs.unbind(&row.path, &icon);
            }
        }
    });

    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let (Some(data), Some(root)) = (row_of(&item.downgrade()), item.child()) else {
            return;
        };
        let icon = icon_of(item);
        let label = icon
            .as_ref()
            .and_then(|i| i.next_sibling())
            .and_downcast::<gtk::Label>();
        if let (Some(icon), Some(label)) = (icon, label) {
            icon.set_from_gicon(&data.icon);
            icon.set_pixel_size(icon_size.get());
            if !data.is_dir {
                thumbs.bind(&data.path, &icon);
            }
            label.set_label(&data.label);
        }
        if let Some(arrow) = root.last_child() {
            arrow.set_visible(data.is_dir);
        }
        // Middle click looks this up to open a new tab.
        unsafe { root.set_data("flux_path", data.path) };
    });

    factory
}

fn row_click(dir: &Path, item: glib::WeakRef<gtk::ListItem>) -> gtk::GestureClick {
    let click = gtk::GestureClick::builder().button(0).build();
    click.connect_pressed(|click, _, _, _| {
        // Keeps the background menu of the active folder from opening too.
        if click.current_button() == gdk::BUTTON_SECONDARY {
            click.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    let dir = dir.to_path_buf();
    click.connect_released(move |click, presses, _, _| {
        let Some(row) = row_of(&item) else {
            return;
        };
        match click.current_button() {
            gdk::BUTTON_PRIMARY if presses == 1 => {
                note_click(row.path.clone());
                pick(&dir, Some(row.path), false);
            }
            gdk::BUTTON_SECONDARY => pick(&dir, Some(row.path), true),
            _ => {}
        }
    });
    click
}

fn row_drag(item: glib::WeakRef<gtk::ListItem>) -> gtk::DragSource {
    let drag = gtk::DragSource::builder()
        .actions(gdk::DragAction::COPY | gdk::DragAction::MOVE)
        .build();
    drag.connect_prepare(move |_, _, _| row_of(&item).map(|row| multi_drag_provider(&[row.path])));
    drag.connect_drag_begin(|drag, _| {
        let icon = gtk::WidgetPaintable::new(drag.widget().as_ref());
        drag.set_icon(Some(&icon), 0, 0);
    });
    drag
}

/// Moves dropped files into `dest`. A `None` leaves the drop to the parent widget.
fn drop_target(dest: impl Fn() -> Option<PathBuf> + 'static) -> gtk::DropTarget {
    let dest = Rc::new(dest);
    let target = gtk::DropTarget::new(
        gdk::FileList::static_type(),
        gdk::DragAction::COPY | gdk::DragAction::MOVE,
    );
    target.set_types(&[gdk::FileList::static_type(), gio::File::static_type()]);
    target.connect_accept({
        let dest = dest.clone();
        move |target, drop| {
            dest().is_some()
                && target
                    .formats()
                    .is_some_and(|formats| formats.match_(&drop.formats()))
        }
    });
    target.connect_drop(move |_, value, _, _| {
        let source_paths: Vec<PathBuf> = if let Ok(list) = value.get::<gdk::FileList>() {
            list.files().iter().filter_map(|f| f.path()).collect()
        } else {
            value
                .get::<gio::File>()
                .ok()
                .and_then(|f| f.path())
                .into_iter()
                .collect()
        };
        let Some(dest_path) = dest().filter(|_| !source_paths.is_empty()) else {
            return false;
        };
        send(AppMsg::FileOps(FileOpsMsg::HandleDrop {
            source_paths,
            dest_path,
        }));
        true
    });
    target
}
