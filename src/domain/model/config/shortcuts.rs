/// User-defined keyboard shortcuts for core application operations.
#[derive(Debug, serde::Deserialize, serde::Serialize, Clone, Default, PartialEq, Eq)]
pub struct ShortcutsConfig {
    /// Shortcut to open a new tab
    pub new_tab: Option<String>,
    /// Shortcut to close the current tab
    pub close_tab: Option<String>,
    /// Shortcut to switch to the next tab
    pub next_tab: Option<String>,
    /// Shortcut to switch to the previous tab
    pub prev_tab: Option<String>,
    /// Key combination to navigate to the user's home directory.
    pub home: Option<String>,
    /// Key combination to toggle the visibility of the header bar.
    pub toggle_header: Option<String>,
    /// Toggles folder grouping placement (first vs last) for the active folder.
    pub toggle_folders_first: Option<String>,
    /// Copy absolute paths of selected items to clipboard.
    #[serde(default)]
    pub copy_path: Option<String>,
    /// Create symlinks from clipboard paths, auto-rename conflicts.
    #[serde(default)]
    pub create_symlink: Option<String>,
    /// Create hardlinks from clipboard paths (directories not supported).
    #[serde(default)]
    pub create_hardlink: Option<String>,
    /// Key combination to open the folder icon picker.
    pub change_icon: Option<String>,
    /// Key combination to reset a folder's icon to default.
    pub reset_icon: Option<String>,
    /// Key combination to exit the application.
    pub quit: Option<String>,
    /// Key combination to open the selected file or enter a directory.
    pub open: Option<String>,
    /// Key combination to move selected items to the trash.
    pub delete: Option<String>,
    /// Key combination to initiate an inline filename edit.
    pub rename: Option<String>,
    /// Key combination to go back in the navigation history.
    pub back: Option<String>,
    /// Key combination to go forward in the navigation history.
    pub forward: Option<String>,
    /// Key combination to reload the current directory contents.
    pub refresh: Option<String>,
    /// Key combination to focus the search interface.
    pub search: Option<String>,
    /// Key combination to display the metadata properties window.
    pub open_properties: Option<String>,
    /// Key combination to toggle the visibility of hidden files.
    pub toggle_hidden: Option<String>,
    /// Key combination to navigate to root directory.
    pub root: Option<String>,
    /// Key combination to open the application settings.
    pub settings: Option<String>,
    /// Key combination to open the menu editor.
    pub menu_editor: Option<String>,
    /// Key combination to rotate through available sorting methods.
    pub cycle_sort: Option<String>,
    /// Key combination to toggle between ascending and descending order.
    pub toggle_sort_order: Option<String>,
    /// Key combination to toggle the visibility of the status bar.
    #[serde(default)]
    pub toggle_statusbar: Option<String>,
    /// Key combination to toggle the visibility of the sidebar.
    #[serde(default)]
    pub toggle_sidebar: Option<String>,
    /// Key combination to toggle the embedded terminal.
    #[serde(default)]
    pub toggle_terminal: Option<String>,
    /// Key combination to toggle the glob-pattern filter bar.
    #[serde(default)]
    pub toggle_filter_bar: Option<String>,
    /// Key combination to cycle through the filter modes.
    #[serde(default)]
    pub cycle_filter_mode: Option<String>,
    /// Key combination to toggle the ephemeral MIME filter on the selection.
    #[serde(default)]
    pub filter_by_mime: Option<String>,
    /// Key combination to toggle the wide preview layout.
    #[serde(default)]
    pub toggle_wide_preview: Option<String>,
    /// Key combination to open the debug window.
    #[serde(default)]
    pub open_debug_window: Option<String>,
    /// Key combination to undo the last file operation.
    #[serde(default)]
    pub undo: Option<String>,
    /// Key combination to redo the last undone file operation.
    #[serde(default)]
    pub redo: Option<String>,
    /// Key combination to toggle the tag panel.
    #[serde(default)]
    pub toggle_tag_panel: Option<String>,
    /// Key combination to toggle the contextual-actions panel.
    #[serde(default)]
    pub toggle_actions_panel: Option<String>,
    /// Key combination to toggle the connect-to-server panel.
    #[serde(default)]
    pub toggle_connect_panel: Option<String>,
    /// Key combination to toggle the location panel.
    #[serde(default)]
    pub toggle_location_panel: Option<String>,
    /// Key combination to toggle between grid and list view.
    #[serde(default)]
    pub toggle_list_mode: Option<String>,
    /// Key combination to put the selected items on the shelf.
    #[serde(default)]
    pub add_to_shelf: Option<String>,
    /// Key combination to split the tab into two sides, or to go back to one.
    #[serde(default)]
    pub toggle_split: Option<String>,
    /// Key combination to copy the selected items to the other side of a split tab.
    #[serde(default)]
    pub copy_to_other_side: Option<String>,
    /// Key combination to move the selected items to the other side of a split tab.
    #[serde(default)]
    pub move_to_other_side: Option<String>,
    /// Key combination to copy the selected items to the clipboard.
    #[serde(default)]
    pub copy: Option<String>,
    /// Key combination to cut the selected items to the clipboard.
    #[serde(default)]
    pub cut: Option<String>,
    /// Key combination to paste items from the clipboard.
    #[serde(default)]
    pub paste: Option<String>,
    /// Key combination to re-anchor the cycle-by-letter folder jump.
    #[serde(default)]
    pub cycle_by_letter_reanchor: Option<String>,
    /// Key combination to cancel the cycle-by-letter folder jump.
    #[serde(default)]
    pub cycle_by_letter_cancel: Option<String>,
    /// Key combination to move keyboard focus one pane to the left.
    #[serde(default)]
    pub focus_pane_left: Option<String>,
    /// Key combination to move keyboard focus one pane to the right.
    #[serde(default)]
    pub focus_pane_right: Option<String>,
}
