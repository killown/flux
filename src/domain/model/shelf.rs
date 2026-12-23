use std::path::{Path, PathBuf};

/// Files collected from any folder, to be moved or copied together.
#[derive(Debug, Default)]
pub struct Shelf {
    items: Vec<PathBuf>,
    /// Bumped on every change, so a late answer about old items is dropped.
    revision: u64,
    /// Where the shelf is being moved to. Items that arrive there leave the shelf.
    placing: Option<PathBuf>,
    pub dragging: bool,
}

impl Shelf {
    pub fn new(items: Vec<PathBuf>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    pub fn items(&self) -> &[PathBuf] {
        &self.items
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Returns whether anything was new.
    pub fn add(&mut self, paths: Vec<PathBuf>) -> bool {
        let before = self.items.len();
        for path in paths {
            if !self.items.contains(&path) {
                self.items.push(path);
            }
        }
        self.changed(self.items.len() != before)
    }

    pub fn remove(&mut self, paths: &[PathBuf]) -> bool {
        let before = self.items.len();
        self.items.retain(|item| !paths.contains(item));
        self.changed(self.items.len() != before)
    }

    pub fn clear(&mut self) -> bool {
        let had_items = !self.items.is_empty();
        self.items.clear();
        self.changed(had_items)
    }

    pub fn place_in(&mut self, dir: Option<PathBuf>) {
        self.placing = dir;
    }

    /// Follows an item, or a folder above it, that was moved or renamed. An item that
    /// arrived where the shelf is being placed is done.
    pub fn moved(&mut self, old: &Path, new: &Path) -> bool {
        let arrived = new.parent().is_some() && new.parent() == self.placing.as_deref();
        if arrived && self.items.iter().any(|item| item == old) {
            return self.remove(&[old.to_path_buf()]);
        }
        let mut any = false;
        for item in &mut self.items {
            if let Ok(rest) = item.strip_prefix(old) {
                *item = if rest.as_os_str().is_empty() {
                    new.to_path_buf()
                } else {
                    new.join(rest)
                };
                any = true;
            }
        }
        self.changed(any)
    }

    fn changed(&mut self, changed: bool) -> bool {
        self.revision += u64::from(changed);
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shelf(items: &[&str]) -> Shelf {
        Shelf::new(items.iter().map(PathBuf::from).collect())
    }

    fn names(shelf: &Shelf) -> Vec<&str> {
        shelf.items().iter().filter_map(|p| p.to_str()).collect()
    }

    #[test]
    fn keeps_each_item_once() {
        let mut s = shelf(&["/a/1"]);
        assert!(!s.add(vec!["/a/1".into()]));
        assert!(s.add(vec!["/a/1".into(), "/b/2".into()]));
        assert_eq!(names(&s), ["/a/1", "/b/2"]);
    }

    #[test]
    fn placed_items_leave_and_skipped_ones_stay() {
        let mut s = shelf(&["/a/1", "/b/2"]);
        s.place_in(Some("/dest".into()));
        // Auto-rename changes the name, not the folder.
        assert!(s.moved(Path::new("/a/1"), Path::new("/dest/1 (1)")));
        assert_eq!(names(&s), ["/b/2"]);
    }

    #[test]
    fn follows_renames_and_moved_parents() {
        let mut s = shelf(&["/a/1", "/a/sub/2", "/ab/3"]);
        assert!(s.moved(Path::new("/a"), Path::new("/z")));
        assert_eq!(names(&s), ["/z/1", "/z/sub/2", "/ab/3"]);
        assert!(!s.moved(Path::new("/q"), Path::new("/r")));
    }
}
