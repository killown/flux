use gtk::gio;
use std::borrow::Cow;

const BUNDLED_DIR: &str = "/org/gtk/libgtk/icons/scalable/actions";

/// Maps a freedesktop icon name to Flux's own version of it, so it looks the
/// same in every icon theme. Names Flux has no icon for are returned as they are.
///
/// Meant for names that come from the config or from GIO. Those keep the
/// standard name when saved.
pub fn bundled_icon(name: &str) -> Cow<'_, str> {
    let base = name.strip_suffix("-symbolic").unwrap_or(name);
    let own = |base: &str| {
        let icon = format!("flux-{base}-symbolic");
        gio::resources_get_info(
            &format!("{BUNDLED_DIR}/{icon}.svg"),
            gio::ResourceLookupFlags::NONE,
        )
        .is_ok()
        .then_some(icon)
    };
    let fallback = || match base {
        _ if base.starts_with("drive-harddisk") => own("drive-harddisk"),
        _ if base.starts_with("drive-removable") => own("drive-removable-media"),
        _ if base.starts_with("media-optical") => own("media-optical"),
        _ if base.starts_with("media-flash") => own("media-flash"),
        "tag-new" => own("tag"),
        "preferences-desktop-wallpaper" => own("folder-pictures"),
        _ => None,
    };
    own(base)
        .or_else(fallback)
        .map_or(Cow::Borrowed(name), Cow::Owned)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn used_icons(dir: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                used_icons(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                out.extend(
                    text.split('"')
                        .filter(|s| s.starts_with("flux-") && s.ends_with("-symbolic"))
                        .map(str::to_string),
                );
            }
        }
    }

    #[test]
    fn every_icon_the_ui_uses_is_bundled() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let resources = std::fs::read_to_string(root.join("data/resources.gresource.xml")).unwrap();
        let mut icons = Vec::new();
        used_icons(&root.join("src/ui"), &mut icons);
        assert!(!icons.is_empty());
        for icon in icons {
            assert!(
                resources.contains(&format!("/{icon}.svg\"")),
                "{icon} is missing from data/resources.gresource.xml"
            );
        }
    }
}
