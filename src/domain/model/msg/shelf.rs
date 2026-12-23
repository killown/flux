use std::path::PathBuf;

/// The shelf: files collected to be moved or copied together later.
#[derive(Debug, Clone)]
pub enum ShelfMsg {
    /// Puts the selected items on the shelf.
    AddSelection,
    Add(Vec<PathBuf>),
    Remove(PathBuf),
    Clear,
    /// Moves or copies everything into the folder shown in the grid.
    Place {
        is_cut: bool,
    },
    /// The whole shelf is being dragged out, or that drag ended.
    Dragging(bool),
    /// Result of looking the items up on disk.
    Checked {
        revision: u64,
        gone: Vec<PathBuf>,
        /// `None` when there are folders on the shelf.
        size: Option<u64>,
    },
}
