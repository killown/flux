//! Tab lifecycle.

use std::path::PathBuf;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum TabsMsg {
    /// Opens multiple directory paths into tabs in a single batch.
    OpenTabs(Vec<PathBuf>),
    /// Opens a new window tab with an optional initial directory path.
    NewTab(Option<PathBuf>),
    /// Closes a tab by index, or closes the currently active tab if `None`.
    CloseTab(Option<usize>),
    /// Switches keyboard focus and display to the tab at the given index.
    SwitchTab(usize),
    /// The user dragged a tab to a new position. `moved_id` is the stable
    /// `TabState.id` of the moved tab, `new_position` is its new visual
    /// position in the `adw::TabView`.
    TabReordered { moved_id: u64, new_position: usize },
    /// Startup: opens the tabs saved last session. `tabs[0]` becomes the first tab and
    /// `active` selects the tab that was active. Empty `tabs` only starts saving tabs.
    RestoreSession {
        tabs: Vec<crate::domain::model::SavedTab>,
        active: usize,
    },
    /// Shows a second folder next to the first one, or goes back to one.
    ToggleSplit,
    /// The user went to the side of the split tab with this id.
    FocusSide(u64),
    /// The focus wandered to the other side on its own, take it back.
    KeepFocus,
    /// Closes one side of the split tab.
    CloseSide(u64),
    /// Copies or moves files to the folder on the other side. Without `sources` it
    /// takes the selection.
    SendToOtherSide {
        is_cut: bool,
        sources: Option<Vec<PathBuf>>,
    },
    /// Writes the open tabs to the state DB.
    SaveOpenTabs,
    /// Cycles to the next tab in sequential order.
    NextTab,
    /// Cycles to the previous tab in reverse sequential order.
    PrevTab,
}
