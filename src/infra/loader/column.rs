use super::get_custom_extension_icon_path;
use crate::domain::model::{FileLoadContext, SortBy};
use crate::utils::helpers::format_display_label;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Everything that decides what a column lists and in which order.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnOptions {
    pub sort: SortBy,
    pub ascending: bool,
    pub folders_first: bool,
    pub show_hidden: bool,
    pub hidden_extensions: Vec<String>,
    pub folder_icons: HashMap<String, String>,
    pub file_icons: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct ColumnEntry {
    pub path: PathBuf,
    pub label: String,
    pub is_dir: bool,
    pub custom_icon: Option<String>,
}

/// Reads `dir` in the same order the main view would show it. Blocking.
pub fn list_column(dir: &Path, options: &ColumnOptions) -> Vec<ColumnEntry> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut items: Vec<FileLoadContext> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !options.show_hidden && name.starts_with('.') {
                return None;
            }
            let path = entry.path();
            let kind = entry.file_type().ok()?;
            let is_dir = kind.is_dir() || (kind.is_symlink() && path.is_dir());
            let extension = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            let key = path.to_string_lossy();
            let icon = options.file_icons.get(key.as_ref()).cloned().or_else(|| {
                if is_dir {
                    options.folder_icons.get(key.as_ref()).cloned()
                } else if extension.is_empty() {
                    None
                } else {
                    get_custom_extension_icon_path(&extension)
                        .map(|p| p.to_string_lossy().into_owned())
                }
            });
            drop(key);
            Some(FileLoadContext::new(
                name.clone(),
                path,
                is_dir,
                name.to_lowercase(),
                extension,
                None,
                false,
                icon,
                kind.is_symlink(),
                false,
            ))
        })
        .collect();

    items.sort_by(|a, b| a.cmp_listing(b, options.sort, options.ascending, options.folders_first));

    items
        .into_iter()
        .map(|item| ColumnEntry {
            label: format_display_label(
                &item.display_name,
                item.is_dir,
                &options.hidden_extensions,
            ),
            path: item.target_path,
            is_dir: item.is_dir,
            custom_icon: item.custom_icon,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> ColumnOptions {
        ColumnOptions {
            sort: SortBy::Name,
            ascending: true,
            folders_first: true,
            show_hidden: false,
            hidden_extensions: Vec::new(),
            folder_icons: HashMap::new(),
            file_icons: HashMap::new(),
        }
    }

    fn names(dir: &Path, options: &ColumnOptions) -> Vec<String> {
        list_column(dir, options)
            .into_iter()
            .map(|entry| entry.label)
            .collect()
    }

    #[test]
    fn follows_the_view_options() {
        let dir = tempfile::tempdir().unwrap();
        for file in ["b.txt", "A.txt", ".hidden"] {
            std::fs::write(dir.path().join(file), "x").unwrap();
        }
        std::fs::create_dir(dir.path().join("zoo")).unwrap();

        let mut o = options();
        assert_eq!(names(dir.path(), &o), ["zoo", "A.txt", "b.txt"]);

        o.folders_first = false;
        o.ascending = false;
        o.show_hidden = true;
        assert_eq!(names(dir.path(), &o), ["b.txt", "A.txt", ".hidden", "zoo"]);
    }

    #[test]
    fn a_missing_folder_is_empty() {
        assert!(list_column(Path::new("/does/not/exist"), &options()).is_empty());
    }
}
