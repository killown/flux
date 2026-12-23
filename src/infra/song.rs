//! Names for songs, from the tags inside the file.

use crate::domain::model::ai::name_from_tags;
use crate::domain::model::NameStyle;
use crate::i18n::tr;
use lofty::prelude::*;
use std::path::{Path, PathBuf};

/// Goes by the name only.
pub fn is_song(path: &Path) -> bool {
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    crate::utils::media::is_audio_file(path)
        || ["opus", "aac", "aif", "aiff", "ape", "wv", "mpc"]
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
}

pub async fn name_from_file(path: PathBuf, style: NameStyle) -> Result<String, String> {
    crate::hit!("name_from_file");
    let tags = tokio::task::spawn_blocking(move || read_tags(&path)).await;
    let (artist, title) = tags
        .ok()
        .flatten()
        .ok_or_else(|| tr("The file could not be read"))?;
    name_from_tags(&artist, &title, style).ok_or_else(|| tr("The song has no title in its tags"))
}

/// Artist and title, empty when missing.
fn read_tags(path: &Path) -> Option<(String, String)> {
    let file = lofty::probe::Probe::open(path).ok()?.read().ok()?;
    let mut tags = file.primary_tag().into_iter().chain(file.tags());
    // Some files carry an empty tag next to the real one.
    let tag = tags.find(|tag| tag.title().is_some_and(|title| !title.trim().is_empty()));
    let text = |value: Option<std::borrow::Cow<str>>| value.unwrap_or_default().into_owned();
    Some(tag.map_or_else(Default::default, |tag| {
        (text(tag.artist()), text(tag.title()))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_are_named_from_their_tags() {
        let dir = tempfile::tempdir().unwrap();
        let make = |name: &str, tags: &[&str]| {
            let path = dir.path().join(name);
            let made = std::process::Command::new("ffmpeg")
                .args(["-v", "error", "-f", "lavfi", "-i", "sine=d=0.2"])
                .args(tags.iter().flat_map(|tag| ["-metadata", tag]))
                .arg(&path)
                .status();
            made.is_ok_and(|status| status.success()).then_some(path)
        };
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let name = |path| runtime.block_on(name_from_file(path, NameStyle::Words));
        if let Some(path) = make("a.flac", &["title=Água", "artist=Ana/Bia"]) {
            assert_eq!(name(path).unwrap(), "Ana Bia - Água");
        }
        if let Some(path) = make("b.flac", &["artist=Ana"]) {
            assert!(name(path).is_err());
        }
        let broken = dir.path().join("c.mp3");
        std::fs::write(&broken, "x").unwrap();
        assert!(name(broken).is_err());
    }
}
