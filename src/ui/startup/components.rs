use crate::app::state::{FluxApp, Panels, PreviewState, SearchState, TerminalState};
use crate::domain::model::{
    AppMsg, ArchiveState, Filters, GitState, NavigationMsg, QuickState, ViewMode,
};
use crate::i18n::tr;
use crate::ui::constants;
use adw::prelude::*;
use gtk::glib;
use relm4::prelude::*;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;

impl FluxApp {
    /// Performs the imperative setup for the Flux application.
    ///
    /// This method decouples the complex state initialization and system monitoring
    /// from the main component file to improve maintainability and compilation speed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn init_components(
        start_path: PathBuf,
        quick_list: Option<Vec<PathBuf>>,
        initial_tag_search: Option<String>,
        no_sidebar: bool,
        no_header: bool,
        no_statusbar: bool,
        root: &adw::Window,
        sender: AsyncComponentSender<Self>,
    ) -> (Self, gtk::Box) {
        crate::hit!("init_components");

        let _ = crate::infra::SENDER.set(sender.input_sender().clone());
        {
            crate::hit!("init_components:css");
            relm4::set_global_css(include_str!("../style.css"));
        }

        // Resource Loading (config and menu awaited, the DB opens in the background)
        let (pending_db, config, menu_actions_list) = Self::load_resources().await;

        // Saved tabs are restored only for a plain launch, which starts in the home folder.
        let restore_tabs =
            config.ui.restore_tabs && dirs::home_dir().as_deref() == Some(start_path.as_path());

        let context_menu_popover = gtk::PopoverMenu::builder().has_arrow(false).build();

        crate::utils::helpers::apply_ui_scale(config.ui.ui_scale);

        let action_group = Self::register_window_actions(root, &sender);

        let files = {
            crate::hit!("init_components:grid");
            Self::build_file_grid(&config, &sender)
        };

        let (tab_view, tab_bar, initial_tab) = {
            crate::hit!("init_components:tabs");
            Self::build_tabs(start_path.clone(), &config, &sender)
        };

        let (sidebar, volume_monitor, network_section, sidebar_root) = {
            crate::hit!("init_components:sidebar");
            Self::build_sidebar(&config, &sender)
        };

        let breadcrumb_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let breadcrumbs = FactoryVecDeque::builder()
            .launch(breadcrumb_box.clone())
            .forward(sender.input_sender(), |v| {
                AppMsg::Navigation(NavigationMsg::Navigate(v))
            });

        let terminal = Self::build_terminal(&config, root, &sender);

        // The DB has been opening in parallel with the UI construction above.
        let state_db = Arc::new(pending_db.wait().await);

        // The saved lists always resume, in the same order, on the same list and
        // the same slot. A list given on the command line is appended as a new
        // list under a unique name and selected for this session, so the lists
        // the user already has are kept. The CLI list is persisted like any
        // other list, so it survives a restart and can be renamed or deleted
        // from the Quick List panel.
        let default_list_name = tr("Quick List");
        let mut initial_quick_groups = state_db.load_quick_groups(&default_list_name);
        if let Some(list) = quick_list {
            let mut deduped: Vec<PathBuf> = Vec::new();
            for p in list {
                if !deduped.contains(&p) {
                    deduped.push(p);
                }
            }
            if !deduped.is_empty() {
                let name = initial_quick_groups.unique_name(&default_list_name);
                if let Ok(idx) = initial_quick_groups.add_list(&name) {
                    initial_quick_groups.add_to(idx, deduped);
                    initial_quick_groups.select(idx);
                }
            }
        }
        let initial_exclusive_list = initial_quick_groups.selected_list().items.clone();
        let initial_exclusive_index = initial_quick_groups.selected_list().index;

        let initial_icon_size = dirs::home_dir()
            .and_then(|home| state_db.get_view(&home).ok().flatten())
            .map(|(_, _, size, _)| size as i32)
            .unwrap_or(config.ui.default_icon_size);

        let effective_sidebar_visible = if no_sidebar {
            false
        } else {
            config.ui.sidebar_visible
        };
        let effective_header_visible = if no_header {
            false
        } else {
            config.ui.header_visible
        };

        let keymap = {
            crate::hit!("init_components:keymap");
            crate::ui::keymap::KeyMap::new(&config.shortcuts)
        };

        let mut model = FluxApp {
            panels: Panels::default(),
            preview: PreviewState {
                cache: std::sync::Arc::new(
                    crate::app::update::view::prefetch::PreviewCache::default(),
                ),
                startup: false,
                wide_sidebar: None,
                fullscreen: None,
                video_launches: std::collections::VecDeque::new(),
                video_cooldown_until: None,
                active_video: None,
                video_source: None,
            },
            filters: Filters {
                mime: None,
                mime_from_space: false,
                extension: None,
                extension_globset: None,
                mode: crate::domain::model::FilterMode::All,
            },
            git: GitState {
                status_dir: PathBuf::new(),
                status_map: std::collections::HashMap::new(),
                in_repo: false,
                active_diff_target: None,
            },
            tab_view,
            tab_bar,
            tabs: vec![initial_tab],
            active_tab_index: 0,
            background: false,
            next_tab_id: 1,
            open_tabs_persist: false,
            saved_open_tabs: None,
            open_tabs_save_armed: false,
            files,
            sidebar,
            breadcrumbs,
            current_path: start_path.clone(),
            current_icon_size: initial_icon_size,
            alt_cycle: None,
            navigate: None,
            history: Vec::new(),
            forward_stack: Vec::new(),
            load_id: Arc::new(AtomicU64::new(0)),
            current_list_icon_size: config.ui.list_icon_size,
            context_menu_popover,
            menu_actions: menu_actions_list,
            active_item_path: None,
            directory_monitor: None,
            action_group,
            shelf: crate::domain::model::Shelf::new(state_db.load_shelf()),
            shelf_bar: crate::ui::shelf::ShelfBar::build(),
            quick: QuickState {
                list: initial_exclusive_list,
                index: initial_exclusive_index,
                groups: initial_quick_groups,
            },
            search: SearchState {
                content_searching: false,
                cancellable: None,
                last_was_advanced: false,
                saved_layout: false,
                saved_max_columns: 20,
                saved_list_mode: false,
                just_opened: false,
            },
            sort_by: config.ui.default_sort,
            sort_ascending: true,
            show_hidden: config.ui.show_hidden_by_default,
            keymap,
            config: config.clone(),
            _volume_monitor: volume_monitor,
            filter: String::new(),
            is_list_mode: config.default_view_mode() != ViewMode::Grid,
            is_column_mode: config.default_column_mode,
            pending_pick: None,
            file_action: None,
            type_ahead: None,
            header_view: constants::VIEW_PATH.to_string(),
            recent_stack: std::collections::VecDeque::with_capacity(
                constants::RECENT_STACK_CAPACITY,
            ),
            state_db: state_db.clone(),
            selection_status: String::new(),
            is_loading: false,
            task_queue: crate::infra::tasks::new_queue(),
            toast_overlay: adw::ToastOverlay::new(),
            last_toast: None,
            term: TerminalState {
                paned: None,
                cleared: false,
                widget: terminal,
                spawned: false,
                visible: false,
                fullscreen: false,
                fullscreen_widget: None,
                fullscreen_box: None,
                fullscreen_spawned: false,
            },
            main_stack: None,
            root_window: Some(root.clone()),
            sidebar_visible: effective_sidebar_visible,
            sidebar_widget: Some(sidebar_root.upcast()),
            header_visible: effective_header_visible,
            header_widget: None,
            statusbar_visible: !no_statusbar,
            auto_hidden_sidebar: false,
            auto_hidden_header: false,
            auto_hidden_statusbar: false,
            recents_has_selection: false,
            recents_label: tr("Clear Recents"),
            recents_tooltip: tr("Clear all recents"),
            archive: ArchiveState {
                locked: false,
                passwords: std::collections::HashMap::new(),
                known_encrypted: std::collections::HashSet::new(),
                pending_keyring_saves: crate::domain::model::PendingSaves::default(),
            },
            network_section,
            transfer_dialog: None,
            command_dialog: None,
            header_path_entry: glib::WeakRef::new(),
            conflict_dialog_active: false,
            file_op_history: crate::ui::undo_redo::FileOpHistory::new(),
            pending_thumbnails: std::collections::HashSet::new(),
            folder_cache: std::collections::HashMap::with_capacity(32),
            scrolled_to_bottom: false,
            active_item_line: 0,
            thumbnail_manager: Arc::new(crate::infra::thumbnails::ThumbnailTaskManager::default()),
        };

        if model.is_list_mode {
            model.files.view.set_max_columns(1);
            model.files.view.set_min_columns(1);
        } else {
            model.files.view.set_max_columns(20);
            model.files.view.set_min_columns(1);
        }
        model.search.saved_list_mode = model.is_list_mode;

        {
            crate::hit!("init_components:actions");
            model.setup_actions(&sender);
        }

        model.recent_stack.push_front(start_path.clone());
        model.update_breadcrumbs();

        Self::start_task_queue_tick(&sender);

        Self::register_app_actions(&model, &sender);

        // Defer background maintenance and initial data fetching to unblock window presentation
        Self::schedule_deferred_startup(&state_db, initial_tag_search, restore_tabs, &sender);

        (model, breadcrumb_box)
    }
}
