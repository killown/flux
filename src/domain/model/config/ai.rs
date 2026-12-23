use serde::{Deserialize, Serialize};

/// How a suggested name is written.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum NameStyle {
    /// `Beach at sunset`
    #[default]
    Words,
    /// `beach-at-sunset`
    Dashes,
    /// `beach_at_sunset`
    Underscores,
}

/// A server that answers the chat API most model servers and services share.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct AiService {
    pub name: String,
    /// Up to and including the version, like `http://localhost:11434/v1`.
    pub url: String,
    /// Whether the keyring has a key for `url`.
    pub has_key: bool,
    pub model: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct AiConfig {
    /// Position in `services` of the one used last.
    pub selected: usize,
    pub style: NameStyle,
    /// Empty for English.
    pub language: String,
    /// Added to every request.
    pub instruction: String,
    pub services: Vec<AiService>,
}
