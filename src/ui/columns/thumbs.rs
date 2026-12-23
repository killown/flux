use crate::utils::media::{get_or_create_thumbnail, may_have_thumbnail};
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::Semaphore;

/// Thumbnails of a side column, loaded for the rows on screen.
pub struct Thumbs {
    permits: Arc<Semaphore>,
    /// `None` is a file that has no thumbnail.
    ready: RefCell<HashMap<PathBuf, Option<gdk::Texture>>>,
    loading: RefCell<HashMap<PathBuf, u64>>,
    ticket: Cell<u64>,
    cells: RefCell<HashMap<PathBuf, glib::WeakRef<gtk::Image>>>,
}

impl Thumbs {
    pub fn new(permits: Arc<Semaphore>) -> Rc<Self> {
        Rc::new(Self {
            permits,
            ready: RefCell::default(),
            loading: RefCell::default(),
            ticket: Cell::new(0),
            cells: RefCell::default(),
        })
    }

    pub fn seed(&self, textures: HashMap<PathBuf, gdk::Texture>) {
        let textures = textures.into_iter().map(|(path, t)| (path, Some(t)));
        self.ready.borrow_mut().extend(textures);
    }

    /// Paints the thumbnail over the icon now if it is known, or once it is loaded.
    pub fn bind(self: &Rc<Self>, path: &Path, image: &gtk::Image) {
        if !may_have_thumbnail(path) {
            return;
        }
        self.cells
            .borrow_mut()
            .insert(path.to_path_buf(), image.downgrade());
        let known = self.ready.borrow().get(path).cloned();
        match known {
            Some(Some(texture)) => image.set_paintable(Some(&texture)),
            Some(None) => {}
            None => self.request(path),
        }
    }

    pub fn unbind(&self, path: &Path, image: &gtk::Image) {
        // The row may already be bound to another cell.
        if self.cell(path).as_ref() == Some(image) {
            self.cells.borrow_mut().remove(path);
        }
    }

    /// The file changed on disk.
    pub fn forget(self: &Rc<Self>, path: &Path) {
        self.ready.borrow_mut().remove(path);
        self.loading.borrow_mut().remove(path);
        if self.cell(path).is_some() {
            self.request(path);
        }
    }

    /// Drops everything. The caller binds the rows again.
    pub fn clear(&self) {
        self.ready.borrow_mut().clear();
        self.loading.borrow_mut().clear();
    }

    fn cell(&self, path: &Path) -> Option<gtk::Image> {
        self.cells.borrow().get(path)?.upgrade()
    }

    fn request(self: &Rc<Self>, path: &Path) {
        if self.loading.borrow().contains_key(path) {
            return;
        }
        let ticket = self.ticket.get() + 1;
        self.ticket.set(ticket);
        self.loading.borrow_mut().insert(path.to_path_buf(), ticket);

        let (this, permits, path) = (
            Rc::downgrade(self),
            self.permits.clone(),
            path.to_path_buf(),
        );
        glib::spawn_future_local(async move {
            let Ok(_permit) = permits.acquire().await else {
                return;
            };
            // Scrolled away or closed while waiting for a turn.
            match this.upgrade() {
                Some(this) if this.cell(&path).is_some() => {}
                Some(this) => {
                    this.finish(&path, ticket);
                    return;
                }
                None => return,
            }
            let file = path.clone();
            let texture = relm4::spawn(async move { get_or_create_thumbnail(&file).await })
                .await
                .ok()
                .flatten();
            let Some(this) = this.upgrade().filter(|this| this.finish(&path, ticket)) else {
                return;
            };
            if let (Some(texture), Some(image)) = (&texture, this.cell(&path)) {
                image.set_paintable(Some(texture));
            }
            this.ready.borrow_mut().insert(path, texture);
        });
    }

    /// False when a newer request took over.
    fn finish(&self, path: &Path, ticket: u64) -> bool {
        let mut loading = self.loading.borrow_mut();
        let current = loading.get(path) == Some(&ticket);
        if current {
            loading.remove(path);
        }
        current
    }
}
