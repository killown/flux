use super::details;
use super::pane::{ColumnPane, ColumnRow};
use super::resize::{edge, Widths};
use super::COLUMNS_CLASS;
use crate::infra::loader::ColumnOptions;
use crate::ui::FileItem;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::Semaphore;

/// Room the columns keep next to a wide panel.
const MIN_VISIBLE: i32 = 360;

/// What the strip needs to know to lay the columns out.
pub struct StripLayout<'a> {
    pub width: i32,
    pub icon_size: i32,
    pub dnd: bool,
    pub thumb_permits: Arc<Semaphore>,
    pub options: &'a dyn Fn(&Path) -> ColumnOptions,
}

/// What the last active column showed.
struct Remembered {
    dir: PathBuf,
    rows: Vec<ColumnRow>,
    thumbs: HashMap<PathBuf, gdk::Texture>,
    scroll: f64,
}

enum Child {
    None,
    Folder(ColumnPane),
    File(PathBuf, gtk::Widget),
}

/// A tab page: the tab's grid, with columns around it while column view is on.
pub struct ColumnStrip {
    pub root: gtk::ScrolledWindow,
    strip: gtk::Box,
    before: gtk::Box,
    grid: gtk::ScrolledWindow,
    grid_edge: gtk::Box,
    after: gtk::Box,
    parents: Vec<ColumnPane>,
    child: Child,
    widths: Widths,
    active: Rc<RefCell<PathBuf>>,
    /// The last active column, to show it as a side column without a blank frame.
    last: Option<Remembered>,
}

impl std::fmt::Debug for ColumnStrip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ColumnStrip({} parents)", self.parents.len())
    }
}

impl ColumnStrip {
    pub fn new(grid: &gtk::ScrolledWindow) -> Self {
        let row = || gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let (strip, before, after) = (row(), row(), row());
        let widths = Widths::default();
        let active = Rc::new(RefCell::new(PathBuf::new()));
        let grid_edge = edge(grid, &widths, {
            let active = active.clone();
            move || active.borrow().clone()
        });
        grid_edge.set_visible(false);
        // Without it the grid asks for less than its minimum. `root` keeps the
        // size away from the window.
        grid.set_propagate_natural_width(true);
        for part in [
            before.upcast_ref::<gtk::Widget>(),
            grid.upcast_ref(),
            grid_edge.upcast_ref(),
            after.upcast_ref(),
        ] {
            strip.append(part);
        }

        super::catch_double_click(&strip);

        let viewport = gtk::Viewport::builder()
            .scroll_to_focus(false)
            .child(&strip)
            .build();
        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .child(&viewport)
            .build();
        // Opening a panel or shrinking the window must not hide the active column.
        root.hadjustment().connect_page_size_notify({
            let (root, strip) = (root.downgrade(), strip.downgrade());
            move |_| {
                if let (Some(root), Some(strip)) = (root.upgrade(), strip.upgrade()) {
                    if strip.has_css_class(COLUMNS_CLASS) {
                        scroll_to_end(&root);
                    }
                }
            }
        });

        Self {
            root,
            strip,
            before,
            grid: grid.clone(),
            grid_edge,
            after,
            parents: Vec::new(),
            child: Child::None,
            widths,
            active,
            last: None,
        }
    }

    pub fn is_shown(&self) -> bool {
        self.strip.has_css_class(COLUMNS_CLASS)
    }

    pub fn remember(
        &mut self,
        dir: &Path,
        rows: Vec<ColumnRow>,
        thumbs: HashMap<PathBuf, gdk::Texture>,
    ) {
        self.last = Some(Remembered {
            dir: dir.to_path_buf(),
            rows,
            thumbs,
            scroll: self.grid.vadjustment().value(),
        });
    }

    pub fn hide(&mut self) {
        if !self.is_shown() {
            return;
        }
        self.strip.remove_css_class(COLUMNS_CLASS);
        self.root.set_hscrollbar_policy(gtk::PolicyType::Never);
        self.root.set_min_content_width(-1);
        self.grid.set_width_request(-1);
        self.grid.set_hexpand(true);
        self.grid_edge.set_visible(false);
        for pane in self.parents.drain(..) {
            self.before.remove(&pane.root);
        }
        self.clear_child();
        self.last = None;
    }

    /// Lays the columns out for `dir` as the active folder.
    pub fn show(&mut self, dir: &Path, layout: &StripLayout) {
        let moved = !self.is_shown() || *self.active.borrow() != dir;
        self.strip.add_css_class(COLUMNS_CLASS);
        self.root.set_hscrollbar_policy(gtk::PolicyType::Automatic);
        self.root.set_min_content_width(MIN_VISIBLE);
        *self.active.borrow_mut() = dir.to_path_buf();
        self.grid.set_hexpand(false);
        self.grid.set_width_request(self.width_of(dir, layout));
        self.grid_edge.set_visible(true);

        let chain = parent_chain(dir, dirs::home_dir().as_deref());
        let before = self.before.clone();
        self.parents.retain(|pane| {
            let keep = chain.iter().any(|d| d == pane.dir());
            if !keep {
                before.remove(&pane.root);
            }
            keep
        });
        for (i, parent) in chain.iter().enumerate() {
            if self.parents.get(i).map(ColumnPane::dir) != Some(parent) {
                let pane = self.make_pane(parent, layout);
                let previous = i.checked_sub(1).map(|p| self.parents[p].root.clone());
                self.before
                    .insert_child_after(&pane.root, previous.as_ref());
                self.parents.insert(i, pane);
            }
            let next = chain.get(i + 1).map_or(dir, PathBuf::as_path);
            self.parents[i].mark(Some(next));
            self.parents[i].refresh((layout.options)(parent), layout.icon_size);
        }

        if moved {
            self.clear_child();
            scroll_to_end(&self.root);
        } else if let Child::Folder(pane) = &self.child {
            pane.refresh((layout.options)(pane.dir()), layout.icon_size);
        }
    }

    /// Shows the contents of the selected folder right of the active column.
    pub fn show_folder(&mut self, dir: &Path, layout: &StripLayout) {
        if matches!(&self.child, Child::Folder(pane) if pane.dir() == dir) {
            return;
        }
        self.clear_child();
        let pane = self.make_pane(dir, layout);
        self.after.append(&pane.root);
        self.child = Child::Folder(pane);
        scroll_to_end(&self.root);
    }

    pub fn show_file(&mut self, item: &FileItem) {
        if matches!(&self.child, Child::File(path, _) if *path == item.path) {
            return;
        }
        self.clear_child();
        let widget = details::build(item);
        self.after.append(&widget);
        self.child = Child::File(item.path.clone(), widget);
        scroll_to_end(&self.root);
    }

    /// Makes the next [`Self::show_file`] read the file again.
    pub fn expire_file(&mut self) {
        if let Child::File(path, _) = &mut self.child {
            path.clear();
        }
    }

    pub fn clear_child(&mut self) {
        match std::mem::replace(&mut self.child, Child::None) {
            Child::None => {}
            Child::Folder(pane) => self.after.remove(&pane.root),
            Child::File(_, widget) => self.after.remove(&widget),
        }
    }

    /// First entry of the folder on the right. The outer `None` means it is
    /// still loading.
    pub fn child_first(&self) -> Option<Option<PathBuf>> {
        match &self.child {
            Child::Folder(pane) if pane.is_loaded() => Some(pane.first()),
            _ => None,
        }
    }

    fn width_of(&self, dir: &Path, layout: &StripLayout) -> i32 {
        self.widths
            .borrow()
            .get(dir)
            .copied()
            .unwrap_or(layout.width)
    }

    fn make_pane(&self, dir: &Path, layout: &StripLayout) -> ColumnPane {
        let pane = ColumnPane::new(
            dir,
            (layout.options)(dir),
            layout.icon_size,
            self.width_of(dir, layout),
            &self.widths,
            layout.dnd,
            layout.thumb_permits.clone(),
        );
        if let Some(last) = self.last.as_ref().filter(|last| last.dir == dir) {
            pane.seed(last.rows.clone(), last.thumbs.clone(), last.scroll);
        }
        pane.load();
        pane
    }
}

fn scroll_to_end(root: &gtk::ScrolledWindow) {
    let frames = std::cell::Cell::new(0);
    root.add_tick_callback(move |root, _| {
        let adjustment = root.hadjustment();
        adjustment.set_value(adjustment.upper() - adjustment.page_size());
        frames.set(frames.get() + 1);
        // The new column gets its size on the first frame.
        if frames.get() < 3 {
            glib::ControlFlow::Continue
        } else {
            glib::ControlFlow::Break
        }
    });
}

/// Folders above `dir`, outermost first. Starts at home when `dir` is inside it,
/// otherwise at the root.
pub fn parent_chain(dir: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let top = home
        .filter(|home| dir.starts_with(home))
        .unwrap_or(Path::new("/"));
    let mut chain: Vec<PathBuf> = dir
        .ancestors()
        .skip(1)
        .take_while(|parent| parent.starts_with(top))
        .map(Path::to_path_buf)
        .collect();
    chain.reverse();
    chain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(dir: &str) -> Vec<String> {
        parent_chain(Path::new(dir), Some(Path::new("/home/u")))
            .iter()
            .map(|p| p.display().to_string())
            .collect()
    }

    #[test]
    fn starts_at_home_inside_home() {
        assert_eq!(chain("/home/u/Git/flux"), ["/home/u", "/home/u/Git"]);
        assert!(chain("/home/u").is_empty());
    }

    #[test]
    fn starts_at_the_root_elsewhere() {
        assert_eq!(chain("/usr/share"), ["/", "/usr"]);
        assert_eq!(chain("/home"), ["/"]);
        assert!(chain("/").is_empty());
    }
}
