use serde::{Deserialize, Serialize};

mod actions;
mod ai;
mod places;
mod shortcuts;
mod terminal;
mod thumbnails;
mod ui;

pub use actions::{ContextAction, CustomAction, MenuEntry};
pub use ai::{AiConfig, AiService, NameStyle};
pub use places::{CustomPlace, DeviceRename};
pub use shortcuts::ShortcutsConfig;
pub use terminal::{TerminalConfig, TerminalPosition};
pub use thumbnails::ThumbnailTypes;
pub use ui::UIConfig;

/// Top-level configuration structure for persistent application settings.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Config {
    /// Visual and behavioral settings for the application window and widgets.
    pub ui: UIConfig,
    /// A collection of user-defined bookmarks and places for the sidebar.
    #[serde(default)]
    pub sidebar: Vec<CustomPlace>,
    /// Custom keybindings for navigating and managing files.
    #[serde(default)]
    pub shortcuts: ShortcutsConfig,
    #[serde(default)]
    pub network_bookmarks: Vec<crate::domain::model::NetworkBookmark>,
    /// Servers and style for file names suggested by a model.
    #[serde(default)]
    pub ai: AiConfig,
    #[serde(default)]
    pub default_list_mode: bool,
    #[serde(default)]
    pub default_column_mode: bool,
}

impl Config {
    pub fn default_view_mode(&self) -> super::ViewMode {
        if self.default_column_mode {
            super::ViewMode::Columns
        } else if self.default_list_mode {
            super::ViewMode::List
        } else {
            super::ViewMode::Grid
        }
    }
}
