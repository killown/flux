use crate::app::state::FluxApp;
use crate::domain::model::{
    AppMsg, FileLoadContext, GitMsg, LoadingMsg, NavigationMsg, ThumbnailsMsg,
};
use crate::infra::loader::get_custom_extension_icon_path;
use crate::ui::FileItem;
use crate::utils;
use adw::prelude::*;
use relm4::prelude::*;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

impl FluxApp {
    pub fn handle_show_loading_spinner(&mut self, session: u64) {
        crate::hit!("handle_show_loading_spinner");
        if self.load_id.load(Ordering::SeqCst) == session {
            self.is_loading = true;
        }
    }

    pub fn handle_folder_loaded_chunk(
        &mut self,
        load_id: u64,
        chunk: Vec<FileLoadContext>,
        is_cached: bool,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_folder_loaded_chunk");
        if self.load_id.load(Ordering::SeqCst) == load_id {
            self.append_context_batch(chunk, load_id, is_cached, sender);
            self.resolve_pending_pick(false);
        }
    }

    pub fn handle_folder_loaded_finish(&mut self, load_id: u64) {
        crate::hit!("handle_folder_loaded_finish");
        if self.load_id.load(Ordering::SeqCst) == load_id {
            self.is_loading = false;
            self.resolve_pending_pick(true);
            if !self.background {
                self.sync_save_search_tag_button();
            }
        }
    }

    pub fn handle_folder_loaded_begin(
        &mut self,
        path: PathBuf,
        load_id: u64,
        items: Vec<FileLoadContext>,
        media_tasks: Vec<(u32, PathBuf)>,
        list_mode: bool,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_folder_loaded_begin");
        if !self.background {
            self.preview.active_video = None;
        }
        self.handle_folder_loaded(path, load_id, items, media_tasks, list_mode, sender);
    }

    pub fn handle_invalidate_cache_and_navigate(
        &mut self,
        path: PathBuf,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_invalidate_cache_and_navigate");
        if let Some(parent) = path.parent() {
            self.folder_cache.remove(&self.cache_key(parent));
        }
        self.folder_cache
            .remove(&self.cache_key(&self.current_path));
        sender.input(AppMsg::Navigation(NavigationMsg::Navigate(path)));
    }

    /// construct and append a slice of FileLoadContext items directly to self.files.
    pub fn append_context_batch(
        &mut self,
        items: Vec<FileLoadContext>,
        load_id: u64,
        _is_cached: bool,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("append_context_batch");
        let max_width_chars = self.config.ui.max_width_chars;
        let grid_spacing = self.config.ui.grid_spacing;
        let is_list_mode = self.is_list_mode;
        let list_icon_size = self.current_list_icon_size;
        let grid_icon_size = self.current_icon_size;
        let config_file_icons = &self.config.ui.file_icons;
        let config_folder_icons = &self.config.ui.folder_icons;

        let cache_key = self
            .current_path
            .canonicalize()
            .unwrap_or_else(|_| self.current_path.clone());
        let cached_thumbs = self.folder_cache.get(&cache_key).map(|c| &c.thumbnails);

        let active_tab = &mut self.tabs[self.active_tab_index];
        let start_idx = active_tab.files.len();
        let mut chunk_media_tasks: Vec<(u32, PathBuf)> = Vec::new();

        let git_map = (self.git.status_dir == self.current_path).then_some(&self.git.status_map);

        // Hoisted out of the per-item loop: euid is process-global and
        // `dirs::cache_dir()` + join allocates a PathBuf that never changes
        // across a chunk. Both were previously re-read once per item.
        let current_uid = unsafe { libc::geteuid() };
        let thumb_cache_root = dirs::cache_dir().map(|c| c.join("thumbnails"));

        for (offset, item) in items.into_iter().enumerate() {
            let grid_idx = start_idx + offset as u32;
            let size = item.size();
            let mtime = item.mtime();
            let is_foreign_owner = item.is_foreign_owner(current_uid);
            let is_empty = if item.is_dir && self.config.ui.show_empty_dir_emblem {
                item.is_empty()
            } else {
                false
            };

            // One allocation per item instead of two: both lookups key the
            // same path string.
            let path_key = item.target_path.to_string_lossy().to_string();
            let is_virtual_dir = item.is_virtual_dir;
            let file_custom_icon = config_file_icons
                .get(&path_key)
                .cloned()
                .or_else(|| {
                    if item.is_dir {
                        config_folder_icons.get(&path_key).cloned()
                    } else if !item.sort_ext.is_empty() {
                        get_custom_extension_icon_path(&item.sort_ext)
                            .map(|p| p.to_string_lossy().into_owned())
                    } else {
                        None
                    }
                })
                .or_else(|| item.custom_icon.clone());

            // A virtual dir shows the `folder_icons` override (the SetFolderIcon
            // flow) or the plain folder icon. File-level icons belong to
            // `original_icon`, which a selected card shows.
            let custom_icon = if is_virtual_dir {
                config_folder_icons.get(&path_key).cloned()
            } else {
                file_custom_icon.clone()
            };

            let icon = if let Some(ref custom) = custom_icon {
                gtk::gio::Icon::for_string(custom).unwrap_or_else(|_| {
                    if is_virtual_dir {
                        utils::icon::get_icon_for_virtual_dir(&item.target_path)
                    } else {
                        utils::icon::get_icon_for_path(&item.target_path, item.is_dir)
                    }
                })
            } else if is_virtual_dir {
                utils::icon::get_icon_for_virtual_dir(&item.target_path)
            } else {
                utils::icon::get_icon_for_path(&item.target_path, item.is_dir)
            };

            // What a selected card shows: the archive's real file icon, never the folder override.
            let original_icon = if is_virtual_dir {
                Some(
                    file_custom_icon
                        .as_deref()
                        .and_then(|c| gtk::gio::Icon::for_string(c).ok())
                        .unwrap_or_else(|| {
                            utils::icon::get_icon_for_path(&item.target_path, false)
                        }),
                )
            } else {
                None
            };

            let thumbnail = cached_thumbs
                .and_then(|m| m.get(&item.target_path))
                .cloned();

            let is_inside_thumb_cache = thumb_cache_root
                .as_ref()
                .is_some_and(|root| item.target_path.starts_with(root));

            if !item.is_dir && thumbnail.is_none() && !is_inside_thumb_cache {
                // The worker already ran the same media classification and set
                // `thumbnail_path` if the file was image/video/exe/audio.
                // Re-running it here duplicated the predicate on the GTK
                // thread, gate on the worker's answer instead.
                if item.thumbnail_path.is_some() {
                    let source = custom_icon
                        .as_ref()
                        .map(PathBuf::from)
                        .or_else(|| item.thumbnail_path.clone())
                        .unwrap_or_else(|| item.target_path.clone());
                    chunk_media_tasks.push((grid_idx, source));
                }
            }

            let git_status = git_map
                .and_then(|m| m.get(&item.target_path))
                .copied()
                .unwrap_or_default();

            // Session-only: a virtual dir hides its archive extensions in the label
            // without touching the persisted `hidden_extensions`.
            let hidden_exts = crate::utils::helpers::effective_hidden_extensions(
                &item.display_name,
                is_virtual_dir,
                &self.config.ui.hidden_extensions,
            );
            let display_label = crate::utils::helpers::format_display_label(
                &item.display_name,
                item.is_dir,
                &hidden_exts,
            );

            let labels = item.labels().clone();
            let is_encrypted_archive = item.is_encrypted_archive
                || self
                    .archive
                    .known_encrypted
                    .contains(item.target_path.as_path());
            let file_item = FileItem::builder(item.display_name, item.target_path, icon)
                .display_label(display_label)
                .is_dir(item.is_dir)
                .is_virtual_dir(is_virtual_dir)
                .is_encrypted_archive(is_encrypted_archive)
                .has_cached_password(item.has_cached_password)
                .original_icon(original_icon)
                .thumbnail(thumbnail)
                .icon_size(if is_list_mode {
                    list_icon_size
                } else {
                    grid_icon_size
                })
                .size(size)
                .mtime(mtime)
                .is_foreign_owner(is_foreign_owner)
                .is_empty(is_empty)
                .expand_labels(item.expand_labels)
                .is_list_mode(is_list_mode)
                .is_custom_icon(custom_icon.is_some())
                .grid_idx(grid_idx)
                .max_width_chars(max_width_chars)
                .grid_spacing(grid_spacing)
                .is_symlink(item.is_symlink)
                .is_broken_symlink(item.is_broken_symlink)
                .show_symlink_emblem(self.config.ui.show_symlink_emblem)
                .git_status(git_status)
                .scale_font_with_icons(self.config.ui.scale_font_with_icons)
                .default_icon_size(self.config.ui.default_icon_size)
                .show_empty_dir_emblem(self.config.ui.show_empty_dir_emblem)
                .disable_drag_and_drop(self.config.ui.disable_drag_and_drop)
                .labels(labels)
                .build();

            self.tabs[self.active_tab_index].files.append(file_item);
        }

        if !chunk_media_tasks.is_empty() {
            if !self.config.ui.lazy_thumbnails {
                self.spawn_thumbnail_loader(
                    chunk_media_tasks,
                    load_id,
                    self.active_tab_index,
                    sender.clone(),
                );
            } else {
                sender.input(AppMsg::Thumbnails(ThumbnailsMsg::CheckVisibleThumbnails));
            }
        }
    }

    /// Streams background folder results into the grid in batches.
    /// Discards stale sessions by checking `load_id`.
    pub fn handle_folder_loaded(
        &mut self,
        path: PathBuf,
        load_id: u64,
        items: Vec<FileLoadContext>,
        media_tasks: Vec<(u32, PathBuf)>,
        list_mode: bool,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("handle_folder_loaded");
        if load_id != self.load_id.load(Ordering::SeqCst) {
            return;
        }

        // Auto list mode: a folder with more items than the threshold opens
        // in list mode regardless of the current session mode.
        if list_mode != self.is_list_mode {
            self.is_list_mode = list_mode;
            if !self.background {
                crate::app::menubar::sync_view_mode(self.view_mode());
            }
        }

        // WARNING: changing this could cause some bugs:
        // Cancels the in-flight ShowLoadingSpinner timer (its session check will now fail)
        // and rebinds load_id so all downstream chunk/finish guards still match self.load_id.
        // The +1 is mandatory: fetch_add returns the old value.
        let load_id = self.load_id.fetch_add(1, Ordering::SeqCst) + 1;

        self.is_loading = false;
        self.archive.locked = false;

        let cache_cap = self.config.ui.folder_cache_capacity;

        if cache_cap == 0 {
            self.folder_cache.clear();
        }

        let cache_key = path.canonicalize().unwrap_or_else(|_| path.clone());
        let is_cached = self.folder_cache.contains_key(&cache_key);

        if !path.to_string_lossy().starts_with("trash://")
            && !path
                .to_string_lossy()
                .starts_with(crate::infra::archive::ARCHIVE_URI)
            && self.filter.is_empty()
            && self.filters.extension_globset.is_none()
            && self.filters.mime.is_none()
            && !is_cached
            && cache_cap > 0
        {
            if self.folder_cache.len() >= cache_cap {
                if let Some(oldest) = self
                    .folder_cache
                    .iter()
                    .min_by_key(|(_, v)| v.last_visited)
                    .map(|(k, _)| k.clone())
                {
                    self.folder_cache.remove(&oldest);
                }
            }

            self.folder_cache.insert(
                cache_key,
                crate::app::state::CachedFolder {
                    items: items.clone(),
                    media_tasks,
                    thumbnails: std::collections::HashMap::new(),
                    last_visited: std::time::Instant::now(),
                },
            );
        }

        // CLEAR the grid completely so Relm4 drops all old FileItems
        // and cleans up widget associations, qdata, and MultiSelection state.
        // WARNING: this is necessary for folder cache, if no clear here, it will start mixing files
        // from different folders and cause all sorts of problems.
        self.remember_column();
        self.tabs[self.active_tab_index].files.clear();

        let tab = &mut self.tabs[self.active_tab_index];
        if self.is_list_mode {
            if tab.files.view.max_columns() != 1 {
                tab.files.view.set_min_columns(1);
                tab.files.view.set_max_columns(1);
            }
        } else if tab.files.view.max_columns() != 20 {
            tab.files.view.set_min_columns(1);
            tab.files.view.set_max_columns(20);
        }

        self.current_path = path;
        self.update_breadcrumbs();

        let path_str = self.current_path.to_string_lossy();
        let can_scan_git = !path_str.starts_with("trash://")
            && !path_str.starts_with("recent:///")
            && !path_str.starts_with(crate::infra::archive::ARCHIVE_URI)
            && !crate::infra::network::is_network_uri(&self.current_path);

        if can_scan_git {
            let target_dir = self.current_path.clone();
            let current_load_id = self.load_id.load(Ordering::SeqCst);
            let s_clone = sender.clone();
            let active = !self.background;
            if self.background {
                self.git.in_repo = false;
            }

            relm4::spawn(async move {
                if let Some(repo_root) = crate::infra::git::find_git_repo_root(&target_dir) {
                    if active {
                        s_clone.input(AppMsg::Git(GitMsg::SetGitRepoActive(true)));
                    }

                    if let Ok(raw_status) =
                        crate::infra::git::query_git_status_for_view(&repo_root, &target_dir).await
                    {
                        s_clone.input(AppMsg::Git(GitMsg::GitStatusReady {
                            path: target_dir,
                            load_id: current_load_id,
                            updates: raw_status,
                        }));
                    }
                } else if active {
                    s_clone.input(AppMsg::Git(GitMsg::SetGitRepoActive(false)));
                }
            });
        } else {
            self.git.in_repo = false;
        }

        if let Some(tab) = self.tabs.get_mut(self.active_tab_index) {
            tab.current_path = self.current_path.clone();
            let title = self
                .current_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| self.current_path.to_string_lossy().to_string());
            tab.title = title.clone();
            if !self.background && (self.active_tab_index as i32) < self.tab_view.n_pages() {
                let page = self.tab_view.nth_page(self.active_tab_index as i32);
                page.set_title(&title);
            }
        }

        let batch_size = self.config.ui.loader_batch_size.max(10);

        let single_batch = items.len() <= batch_size;
        if single_batch {
            self.append_context_batch(items, load_id, is_cached, sender);
        } else {
            let mut remaining = items;
            let first_batch: Vec<FileLoadContext> = remaining.drain(..batch_size).collect();
            self.append_context_batch(first_batch, load_id, is_cached, sender);

            let session_arc = self.load_id.clone();
            let sender_clone = sender.clone();
            let mut chunks: Option<Vec<Vec<FileLoadContext>>> = {
                let mut v: Vec<Vec<FileLoadContext>> =
                    remaining.chunks(batch_size).map(|c| c.to_vec()).collect();
                v.reverse();
                Some(v)
            };

            glib::idle_add_local(move || {
                if session_arc.load(Ordering::SeqCst) != load_id {
                    chunks.take(); // free all pending item data immediately
                    return glib::ControlFlow::Break;
                }

                if let Some(chunk) = chunks.as_mut().and_then(|v| v.pop()) {
                    sender_clone.input(AppMsg::Loading(LoadingMsg::FolderLoadedChunk {
                        load_id,
                        chunk,
                        is_cached,
                    }));

                    if chunks.as_ref().map(|v| v.is_empty()).unwrap_or(true) {
                        sender_clone
                            .input(AppMsg::Loading(LoadingMsg::FolderLoadedFinish { load_id }));
                        glib::ControlFlow::Break
                    } else {
                        glib::ControlFlow::Continue
                    }
                } else {
                    glib::ControlFlow::Break
                }
            });
        }

        if let Some(selection_model) = self.tabs[self.active_tab_index]
            .files
            .view
            .model()
            .and_then(|m| m.downcast::<gtk::MultiSelection>().ok())
        {
            selection_model.unselect_all();
        }

        // Keep whichever embedded terminal is currently visible in sync with
        // navigation. The bottom pane and the sidebar panel are mutually
        // exclusive: only one is spawned at a time, so only one needs to be
        // respawned here. The full-window terminal is deliberately absent: its
        // shell keeps running (and keeps its own cwd) across navigation.
        let active_terminal: Option<crate::infra::terminal::Terminal> = if self.background {
            None
        } else if self.panels.terminal.visible {
            self.panels.terminal.extras.terminal.clone()
        } else if self.term.visible {
            Some(self.term.widget.clone())
        } else {
            None
        };

        if let Some(term) = active_terminal {
            let path_str = self.current_path.to_string_lossy();
            let effective_path = if path_str.starts_with(crate::infra::archive::ARCHIVE_URI) {
                crate::infra::archive::parse_archive_uri(&path_str)
                    .map(|(archive_path, _)| {
                        archive_path
                            .parent()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_else(|| "/".to_string())
                    })
                    .unwrap_or_else(|| "/".to_string())
            } else if crate::infra::network::is_network_uri(&self.current_path) {
                std::env::var("HOME").unwrap_or_else(|_| "/".to_string())
            } else {
                path_str.to_string()
            };

            // Only respawn if the terminal is idle and we actually changed
            // directories. This prevents killing the shell when the user
            // just typed `cd` inside the terminal itself.
            if term
                .state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_idle()
            {
                term.respawn(&effective_path);
            }
        }

        self.selection_status.clear();

        // CLI `--preview`: the panel is already open, fill it as soon as the first batch is in.
        if !self.background {
            self.schedule_startup_preview_selection();
        }

        // Navigate mode: land on the first item so the arrow keys work at once.
        if !self.background {
            self.select_first_for_navigate();
        }

        self.resolve_pending_pick(single_batch);
        self.sync_column_child();
    }
}
