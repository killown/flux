use super::pages::header::{
    build_empty_trash_button, build_extract_archive_button, build_filter_toggle,
    build_git_menu_button, build_list_toggle, build_main_menu_button, build_preview_toggle,
    build_recents_button, build_sort_indicator, build_split_toggle, build_view_button,
    build_view_slot, fit_view_switch, icon_row,
};
use super::pages::panels::{panel_revealer, PANEL_TRANSITION_MS};
use crate::app::state::FluxApp;
use crate::domain::model::{
    ActionsMsg, AppMsg, FileOpsMsg, NavigationMsg, SearchMsg, TasksMsg, ThumbnailsMsg, TransferMsg,
    ViewMode, ViewMsg,
};
use crate::i18n::tr;
use crate::ui::constants;
use adw::gdk;
use adw::prelude::*;
use gtk::glib::{self};
use relm4::prelude::*;
use std::path::PathBuf;

impl FluxApp {
    /// Connects the vertical scroll adjustment of a tab's ScrolledWindow to the viewport loader.
    pub fn connect_tab_scroller(
        scroller: &gtk::ScrolledWindow,
        tab_id: u64,
        sender: &AsyncComponentSender<Self>,
    ) {
        crate::hit!("connect_tab_scroller");
        let vadj = scroller.vadjustment();
        let s_scroll = sender.clone();
        let scroll_debounce: std::rc::Rc<std::cell::Cell<Option<glib::SourceId>>> =
            std::rc::Rc::new(std::cell::Cell::new(None));

        vadj.connect_value_changed(move |adj| {
            let at_bottom = adj.value() >= adj.upper() - adj.page_size() - 5.0;
            s_scroll.input(AppMsg::View(ViewMsg::SetScrolledToBottom(at_bottom)));

            if let Some(source_id) = scroll_debounce.take() {
                source_id.remove();
            }

            let adj_clone = adj.clone();
            let sender_clone = s_scroll.clone();
            let timer_cell = scroll_debounce.clone();

            let timeout_id =
                glib::timeout_add_local_once(std::time::Duration::from_millis(20), move || {
                    timer_cell.set(None);

                    let val = adj_clone.value();
                    let page_size = adj_clone.page_size();
                    let lower = adj_clone.lower();
                    let upper = adj_clone.upper();

                    let max_scroll = (upper - page_size - lower).max(1.0);
                    let progress_top = ((val - lower) / max_scroll).clamp(0.0, 1.0);
                    let progress_bottom = ((val + page_size - lower) / max_scroll).clamp(0.0, 1.0);

                    sender_clone.input(AppMsg::Thumbnails(
                        ThumbnailsMsg::UpdateVisibleThumbnailsViewport {
                            tab_id,
                            progress_top,
                            progress_bottom,
                        },
                    ));
                });

            scroll_debounce.set(Some(timeout_id));
        });
    }
}

#[relm4::component(pub, async)]
impl SimpleAsyncComponent for FluxApp {
    type Init = crate::domain::model::AppInit;
    type Input = AppMsg;
    type Output = ();

    view! {
        /// Main application window for the Flux file manager.
        adw::Window {
            #[watch]
            set_title: Some(&if model.current_path.to_string_lossy().starts_with(constants::TRASH_URI) {
                tr("Trash")
            } else {
                model.current_path.file_name()
                    .unwrap_or_else(|| std::ffi::OsStr::new("/"))
                    .to_string_lossy()
                    .into_owned()
            }),

            #[watch]
            set_decorated: model.config.ui.show_csd,

            // Root stack: the file manager ("fm", first child, so visible by default)
            // and the full-window terminal ("terminal"). A Stack rather than an
            // Overlay, so the hidden page is unmapped and its controllers are inert.
            // The "fm" subtree below is intentionally not re-indented, to keep the
            // diff reviewable.
            #[name = "main_stack"]
            gtk::Stack {
                set_hexpand: true,
                set_vexpand: true,
                set_transition_type: gtk::StackTransitionType::Crossfade,
                set_transition_duration: 150,

            /// UI LAYOUT
            add_child = &gtk::Box {
                set_orientation: gtk::Orientation::Horizontal,
                set_hexpand: true,
                set_vexpand: true,

                /// Left sidebar for system places and user bookmarks.
                /// resize handle overlaid on its right edge so it takes no layout space.
                gtk::Overlay {
                    #[name = "sidebar_box"]
                    #[wrap(Some)]
                    set_child = &gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_width_request: model.config.ui.sidebar_width,
                        add_css_class: constants::SIDEBAR_CSS_CLASS,
                        add_css_class: constants::SIDEBAR_ROOT_CSS_CLASS,
                        #[watch]
                        set_visible: model.sidebar_visible && !model.auto_hidden_sidebar,

                        gtk::WindowControls {
                            #[watch]
                            set_visible: model.config.ui.show_csd && model.config.ui.window_controls_left,
                            set_side: gtk::PackType::Start,
                            set_decoration_layout: Some("close,minimize,maximize"),
                            set_margin_top: 8,
                            set_margin_start: 8,
                            set_margin_bottom: 8,
                        },

                        #[name = "sidebar_container"]
                        gtk::ScrolledWindow {
                            set_vexpand: true,
                        },
                    },

                    /// Drag handle on the right edge of the sidebar
                    #[name = "sidebar_resize_handle"]
                    add_overlay = &gtk::Separator {
                        set_orientation: gtk::Orientation::Vertical,
                        set_halign: gtk::Align::End,
                        set_width_request: 6,
                        add_css_class: "sidebar-resize-handle",
                        #[watch]
                        set_visible: model.sidebar_visible && !model.auto_hidden_sidebar,
                    },
                },

                /// Main content container for the header and file browser using AdwToolbarView.
                #[name = "toolbar_view"]
                adw::ToolbarView {
                    set_hexpand: true,
                    set_vexpand: true,

                    /// Top-level navigation and state toolbar.
                    #[name = "header_bar"]
                    add_top_bar = &adw::HeaderBar {
                        #[watch]
                        set_visible: model.header_visible && !model.panels.preview.visible && !model.auto_hidden_header,
                        #[watch]
                        set_show_start_title_buttons: false,
                        #[watch]
                        set_show_end_title_buttons: false,

                        pack_start = &gtk::Box {
                            add_css_class: "flux-header-group",
                            set_valign: gtk::Align::Center,

                            gtk::Button {
                                set_icon_name: constants::ICON_BACK,
                                connect_clicked => AppMsg::Navigation(NavigationMsg::GoBack),
                                #[watch] set_sensitive: !model.history.is_empty(),
                                connect_realize => |w| FluxApp::set_cursor_pointer(w.as_ref(), true),
                            },
                            gtk::Button {
                                set_icon_name: constants::ICON_FORWARD,
                                connect_clicked => AppMsg::Navigation(NavigationMsg::GoForward),
                                #[watch] set_sensitive: !model.forward_stack.is_empty(),
                                connect_realize => |w| FluxApp::set_cursor_pointer(w.as_ref(), true),
                            },
                        },

                        // WARNING: If you remove #[watch] here, Ctrl+F and double-click
                        // on breadcrumbs will stop working. The stack won't switch to
                        // VIEW_SEARCH or VIEW_ENTRY. This binding is critical.
                        /// Multi-state title stack for Breadcrumbs, Path Entry, and Search modes.
                        #[wrap(Some)]
                        set_title_widget: header_stack = &gtk::Stack {
                            // Take all the room the header bar leaves, so the
                            // breadcrumbs can show as many segments as fit.
                            set_halign: gtk::Align::Fill,
                            set_hexpand: true,
                            set_transition_type: gtk::StackTransitionType::Crossfade,

                            /// Interactive breadcrumb container for directory parent navigation.
                            #[name = "path_entry"]
                            add_child = &gtk::ScrolledWindow {
                                // Natural width = the whole path, so the header bar can shift
                                // the bar off-center to use the free room on either side.
                                set_propagate_natural_width: true,
                                set_min_content_width: constants::SCROLLED_WINDOW_MIN_WIDTH,
                                set_hscrollbar_policy: gtk::PolicyType::External,
                                set_vscrollbar_policy: gtk::PolicyType::Never,
                                set_halign: gtk::Align::Fill,
                                set_hexpand: true,
                                // On resize or rebuild, hide the oldest parents that no longer
                                // fit instead of shortening labels. The guard stops the
                                // visibility changes from re-entering the handlers.
                                connect_realize => |sw| {
                                    let adj = sw.hadjustment();
                                    let busy = std::rc::Rc::new(std::cell::Cell::new(false));
                                    let weak = sw.downgrade();
                                    let refit = move |a: &gtk::Adjustment| {
                                        let Some(sw) = weak.upgrade() else { return };
                                        if busy.replace(true) {
                                            return;
                                        }
                                        crate::ui::components::fit_to_width(&sw);
                                        a.set_value(a.upper() - a.page_size());
                                        busy.set(false);
                                    };
                                    adj.connect_upper_notify(refit.clone());
                                    adj.connect_page_size_notify(refit);
                                },

                                #[local_ref]
                                breadcrumb_box -> gtk::Box {
                                    set_orientation: gtk::Orientation::Horizontal,
                                    add_css_class: "linked",
                                    set_spacing: 0,
                                    set_halign: gtk::Align::Center,
                                    set_valign: gtk::Align::Center,
                                    set_focusable: false,
                                    set_can_focus: false,
                                    connect_realize => |w| FluxApp::set_cursor_pointer(w.as_ref(), true),

                                    add_controller = gtk::EventControllerKey {
                                        set_propagation_phase: gtk::PropagationPhase::Capture,
                                        connect_key_pressed => move |ctrl, keyval, _, _| {
                                            let widget = ctrl.widget().unwrap();
                                            let b = widget.downcast_ref::<gtk::Box>().unwrap();

                                            let mut focused: Option<gtk::Widget> = None;
                                            let mut child = b.first_child();
                                            while let Some(w) = child {
                                                if w.has_focus() {
                                                    focused = Some(w.clone());
                                                    break;
                                                }
                                                child = w.next_sibling();
                                            }
                                            match keyval {
                                                gdk::Key::Left => {
                                                    if let Some(prev) = focused.as_ref().and_then(|w| w.prev_sibling()) {
                                                        prev.grab_focus();
                                                    } else if let Some(last) = b.last_child() {
                                                        last.grab_focus();
                                                    }
                                                    glib::Propagation::Stop
                                                }
                                                gdk::Key::Right => {
                                                    if let Some(next) = focused.as_ref().and_then(|w| w.next_sibling()) {
                                                        next.grab_focus();
                                                    } else if let Some(first) = b.first_child() {
                                                        first.grab_focus();
                                                    }
                                                    glib::Propagation::Stop
                                                }
                                                gdk::Key::Home => {
                                                    if let Some(first) = b.first_child() {
                                                        first.grab_focus();
                                                    }
                                                    glib::Propagation::Stop
                                                }
                                                gdk::Key::End => {
                                                    if let Some(last) = b.last_child() {
                                                        last.grab_focus();
                                                    }
                                                    glib::Propagation::Stop
                                                }
                                                _ => glib::Propagation::Proceed,
                                            }
                                        }
                                    },
                                    add_controller = gtk::GestureClick {
                                        set_propagation_phase: gtk::PropagationPhase::Capture,
                                        connect_pressed[sender] => move |_, n_press, _, _| {
                                            if n_press == 2 {
                                                sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_ENTRY.to_string())));
                                            }
                                        }
                                    },
                                    connect_map => |container| {
                                        if let Some(last) = container.last_child() {
                                            last.grab_focus();
                                        }
                                    },
                                }
                            } -> { set_name: constants::VIEW_PATH },

                            /// HIG-style centered switcher for the Preview / Details
                            add_child = &gtk::Box {
                                set_halign: gtk::Align::Center,
                                set_valign: gtk::Align::Center,

                                #[watch]
                                set_visible: model.panels.preview.visible,

                                append = &adw::ViewSwitcher {
                                    #[watch]
                                    set_stack: model.panels.preview.extras.preview_view_stack.as_ref(),
                                    set_policy: adw::ViewSwitcherPolicy::Wide,
                                    set_halign: gtk::Align::Center,
                                },
                            } -> { set_name: "preview-switcher" },

                            /// Direct path entry field for manual location input.
                            add_child = &adw::Clamp {
                                set_maximum_size: constants::LOCATION_ENTRY_WIDTH_REQUEST,
                                set_tightening_threshold: constants::LOCATION_ENTRY_WIDTH_REQUEST,
                                #[name = "header_path_entry"]
                                #[wrap(Some)]
                                set_child = &gtk::Entry {
                                    set_hexpand: true,
                                    set_max_width_chars: constants::BREADCRUMB_MAX_WIDTH_CHARS as i32,

                                    connect_map => |entry| {
                                        let pos = entry.text_length() as i32;
                                        entry.set_position(pos);
                                        entry.grab_focus();
                                    },
                                    add_controller = gtk::EventControllerKey {
                                        connect_key_pressed[sender] => move |_, keyval, _, _| {
                                            if keyval == gdk::Key::Escape {
                                                sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_PATH.to_string())));
                                                return glib::Propagation::Stop;
                                            }
                                            glib::Propagation::Proceed
                                        }
                                    },
                                    connect_activate[sender] => move |entry| {
                                        let path_str = entry.text().to_string();
                                        if !path_str.is_empty() {
                                            let normalized_path = Self::expand_path(&path_str);
                                            sender.input(AppMsg::Navigation(NavigationMsg::Navigate(normalized_path)));
                                        }
                                        sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_PATH.to_string())));
                                    },
                                },
                            } -> { set_name: constants::VIEW_ENTRY },

                            /// Content search layout container
                            add_child = &adw::Clamp {
                                set_maximum_size: constants::SEARCH_ENTRY_WIDTH_REQUEST,
                                set_tightening_threshold: constants::SEARCH_ENTRY_WIDTH_REQUEST,
                                #[wrap(Some)]
                                set_child = &gtk::Box {
                                    set_orientation: gtk::Orientation::Horizontal,
                                    set_spacing: constants::HEADER_BTN_SPACING,

                                    /// Filtering and search input field.
                                    append = &gtk::SearchEntry {
                                        set_hexpand: true,
                                        #[track = "model.search.just_opened"]
                                        set_text: &model.filter,
                                        add_controller = gtk::EventControllerKey {
                                            connect_key_pressed[sender] => move |_, keyval, _, _| {
                                                if keyval == gdk::Key::Escape {
                                                    sender.input(AppMsg::Search(SearchMsg::CancelContentSearch));
                                                    sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_PATH.to_string())));
                                                    return glib::Propagation::Stop;
                                                }
                                                glib::Propagation::Proceed
                                            }
                                        },
                                        // Enter key triggers content search if it's a ':' query
                                        connect_activate[sender] => move |entry| {
                                            let raw_text = entry.text().to_string();
                                            if raw_text.starts_with(':') {
                                                if let Some((term, ext_filter)) = crate::utils::search::parse_content_search_query(&raw_text) {
                                                    sender.input(AppMsg::Search(SearchMsg::StartContentSearch(term, ext_filter)));
                                                }
                                            } else {
                                                sender.input(AppMsg::Search(SearchMsg::UpdateFilter(raw_text)));
                                            }
                                        },
                                        // Live search for standard filters (size, time, filenames)
                                        connect_search_changed[sender] => move |entry| {
                                            let text = entry.text().to_string();
                                            if !text.starts_with(':') {
                                                sender.input(AppMsg::Search(SearchMsg::UpdateFilter(text)));
                                            }
                                        },
                                        connect_map[sender] => move |e| {
                                            e.grab_focus();
                                            let e_ptr = e.clone();
                                            let s_clone = sender.clone();
                                            glib::idle_add_local_once(move || {
                                                let pos = e_ptr.text().chars().count() as i32;
                                                e_ptr.set_position(pos);
                                                e_ptr.select_region(pos, pos);
                                                s_clone.input(AppMsg::Search(SearchMsg::CloseSearchSync));
                                            });
                                        },
                                        connect_stop_search[sender] => move |_| {
                                            sender.input(AppMsg::Search(SearchMsg::CancelContentSearch));
                                            sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_PATH.to_string())));
                                        },
                                        add_controller = gtk::GestureClick {
                                            connect_pressed[sender] => move |_, _, _, _| {
                                                sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_ENTRY.to_string())));
                                            }
                                        },
                                    },
                                    /// Activity indicator for content search.
                                    append = &gtk::Spinner {
                                        #[watch]
                                        set_spinning: model.is_loading || model.search.content_searching,
                                        #[watch]
                                        set_visible: model.is_loading || model.search.content_searching,
                                    },

                                    /// Cancellation button for content search operations.
                                    append = &gtk::Button {
                                        set_icon_name: "flux-process-stop-symbolic",
                                        add_css_class: constants::DESTRUCTIVE_ACTION_CLASS,
                                        #[watch]
                                        set_visible: model.search.content_searching,
                                        connect_clicked => AppMsg::Search(SearchMsg::CancelContentSearch),
                                    },
                                },
                            } -> { set_name: constants::VIEW_SEARCH },

                            // Filter entry child, user types one or more glob patterns separated by comma.
                            // Committing (Enter) or pressing Escape exits back to VIEW_PATH.
                            add_child = &adw::Clamp {
                                set_maximum_size: constants::SEARCH_ENTRY_WIDTH_REQUEST,
                                set_tightening_threshold: constants::SEARCH_ENTRY_WIDTH_REQUEST,
                                #[wrap(Some)]
                                set_child = &gtk::Box {
                                    set_orientation: gtk::Orientation::Horizontal,
                                    set_spacing: constants::HEADER_BTN_SPACING,

                                    append = &gtk::Entry {
                                        set_hexpand: true,
                                        set_placeholder_text: Some(&tr("Patterns: *.py, image/*, audio/*")),
                                        set_secondary_icon_name: Some("flux-edit-clear-symbolic"),
                                        set_secondary_icon_tooltip_text: Some(&tr("Clear filter")),

                                        connect_map => |e| { e.grab_focus(); },

                                        connect_icon_press[sender] => move |_, pos| {
                                            if pos == gtk::EntryIconPosition::Secondary {
                                                sender.input(AppMsg::Search(SearchMsg::ClearExtensionFilter));
                                                sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_PATH.to_string())));
                                            }
                                        },

                                        connect_activate[sender] => move |entry| {
                                            let raw = entry.text().to_string();
                                            let patterns: Vec<String> = raw
                                                .split(',')
                                                .map(|p| p.trim().to_lowercase())
                                                .filter(|p| !p.is_empty())
                                                .collect();
                                            if patterns.is_empty() {
                                                sender.input(AppMsg::Search(SearchMsg::ClearExtensionFilter));
                                                sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_PATH.to_string())));
                                            } else {
                                                // Recursive search: walk the current directory tree and
                                                // present every file whose name matches the glob pattern(s).
                                                sender.input(AppMsg::Search(SearchMsg::SetExtensionFilter(patterns)));
                                                sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_PATH.to_string())));
                                            }
                                        },

                                        add_controller = gtk::EventControllerKey {
                                            connect_key_pressed[sender] => move |_, keyval, _, _| {
                                                if keyval == gdk::Key::Escape {
                                                    sender.input(AppMsg::Search(SearchMsg::SwitchHeader(constants::VIEW_PATH.to_string())));
                                                    return glib::Propagation::Stop;
                                                }
                                                glib::Propagation::Proceed
                                            }
                                        },
                                    },
                                },
                            } -> { set_name: constants::VIEW_FILTER },

                            // Must stay AFTER every named child: relm4 applies properties in
                            // source order, and selecting a child by name before it is added
                            // makes GTK warn "Child name 'path' not found in GtkStack".
                            // Keep #[watch], it is what switches breadcrumbs/entry/search.
                            #[watch]
                            set_visible_child_name: &model.header_view,
                        },

                        pack_end = &gtk::Box {
                            #[watch]
                            set_visible: model.config.ui.show_csd && !model.config.ui.window_controls_left,

                            #[name = "controls_separator"]
                            gtk::Separator {
                                set_visible: false,
                                add_css_class: "flux-header-separator",
                            },
                            gtk::WindowControls {
                                set_side: gtk::PackType::End,
                                set_decoration_layout: Some(":maximize,minimize,close"),
                                // Empty when the desktop shows no buttons.
                                connect_empty_notify[controls_separator] => move |controls| {
                                    controls_separator.set_visible(!controls.is_empty());
                                },
                            },
                        },

                        pack_end = &build_main_menu_button() -> gtk::MenuButton {
                            #[wrap(Some)]
                            set_popover: main_menu_popover = &gtk::PopoverMenu::from_model(
                                Option::<&gtk::gio::MenuModel>::None,
                            ) {
                                set_has_arrow: false,
                            }
                        },

                        /// Switches between grid, list and columns.
                        pack_end = &gtk::Box {
                            set_valign: gtk::Align::Center,
                            #[watch]
                            set_visible: model.config.ui.header_show_view,

                            #[name = "view_slot"]
                            append = &build_view_slot() -> gtk::ScrolledWindow {
                                #[wrap(Some)]
                                set_child = &gtk::Box {
                                    add_css_class: "flux-header-group",

                                    #[name = "grid_button"]
                                    append = &build_view_button(&sender, ViewMode::Grid) -> gtk::ToggleButton {
                                        #[watch]
                                        set_active: model.view_mode() == ViewMode::Grid,
                                    },
                                    append = &build_view_button(&sender, ViewMode::List) -> gtk::ToggleButton {
                                        set_group: Some(&grid_button),
                                        #[watch]
                                        set_active: model.view_mode() == ViewMode::List,
                                    },
                                    append = &build_view_button(&sender, ViewMode::Columns) -> gtk::ToggleButton {
                                        set_group: Some(&grid_button),
                                        #[watch]
                                        set_active: model.view_mode() == ViewMode::Columns,
                                    },
                                },
                            },

                            #[name = "view_button"]
                            append = &build_list_toggle(&sender) -> gtk::ToggleButton {
                                set_visible: false,
                                #[watch]
                                set_icon_name: if model.is_column_mode {
                                    "flux-view-dual-symbolic"
                                } else {
                                    "flux-view-list-symbolic"
                                },
                                #[watch]
                                set_active: model.is_list_mode,
                            },
                        },

                        // Filter toggle button, opens the VIEW_FILTER stack child.
                        // Active state tracks whether any patterns are set.
                        pack_end = &build_filter_toggle(&sender) -> gtk::ToggleButton {
                            #[watch]
                            set_active: model.filters.extension.is_some(),
                            #[watch]
                            set_visible: model.config.ui.header_show_filter,
                        },

                        /// Shows a second folder next to the first one.
                        pack_end = &build_split_toggle(&sender) -> gtk::ToggleButton {
                            #[watch]
                            set_active: model.other_side().is_some(),
                            #[watch]
                            set_visible: model.config.ui.header_show_split,
                        },

                        /// Toggle the peek-preview right-side panel.
                        pack_end = &build_preview_toggle(&sender) -> gtk::ToggleButton {
                            #[watch]
                            set_active: model.panels.preview.visible,
                            #[watch]
                            set_visible: model.config.ui.header_show_preview,
                        },

                        // Buttons that come and go sit here, so the menu never moves.
                        /// Destructive action button to purge the Trash directory.
                        pack_end = &build_empty_trash_button(&sender) -> gtk::Button {
                            #[watch]
                            set_visible: model.current_path.to_string_lossy() == constants::TRASH_URI,
                        },

                        pack_end = &build_extract_archive_button(&sender) -> gtk::Button {
                            #[watch]
                            set_visible: model.can_extract_current_archive(),
                        },

                        /// Git actions dropdown, visible only inside a repo.
                        pack_end = &build_git_menu_button() -> gtk::MenuButton {
                            #[watch]
                            set_visible: model.git.in_repo,
                            #[wrap(Some)]
                            set_popover: git_menu_popover = &gtk::PopoverMenu::from_model(
                                Option::<&gtk::gio::MenuModel>::None,
                            ) {
                                set_has_arrow: false,
                            },
                        },

                        /// Contextual button for Recents
                        pack_end = &build_recents_button(&sender) -> gtk::Button {
                            #[watch]
                            set_visible: model.current_path.to_string_lossy() == constants::RECENT_URI,
                            #[watch]
                            set_tooltip_text: Some(&model.recents_tooltip),

                            #[wrap(Some)]
                            set_child = &icon_row("flux-edit-clear-symbolic") -> gtk::Box {
                                gtk::Label {
                                    #[watch]
                                    set_label: &model.recents_label,
                                },
                            },
                        },

                        /// Visual indicator of the current active sorting mode.
                        pack_end = &build_sort_indicator(&sender) -> gtk::Box {
                            #[watch]
                            set_visible: model.config.ui.header_show_sort,

                            gtk::Image {
                                add_css_class: "dimmed",
                                set_pixel_size: constants::STATUS_ICON_SIZE,
                                #[watch]
                                set_icon_name: Some(if model.sort_ascending {
                                    constants::ICON_SORT_ASCENDING
                                } else {
                                    constants::ICON_SORT_DESCENDING
                                }),
                            },
                            #[name = "sort_label"]
                            gtk::Label {
                                set_ellipsize: gtk::pango::EllipsizeMode::End,
                                add_css_class: constants::SORT_LABEL_CLASS,
                                add_css_class: "dimmed",
                                #[watch]
                                set_label: &model.sort_name(),
                            }
                        },
                    },

                    // Filter chip bar, slides in below the header when patterns are active.
                    add_top_bar = &gtk::Revealer {
                        set_transition_type: gtk::RevealerTransitionType::SlideDown,
                        set_transition_duration: 150,
                        #[watch]
                        set_reveal_child: model.filters.extension.is_some(),
                        #[watch]
                        set_visible: model.filters.extension.is_some(),

                        #[name = "filter_bar"]
                        gtk::Box {
                            set_orientation: gtk::Orientation::Horizontal,
                            set_spacing: 6,
                            set_margin_start: 8,
                            set_margin_end: 8,
                            set_margin_top: 4,
                            set_margin_bottom: 4,
                            add_css_class: constants::FILTER_BAR_CSS_CLASS,

                            gtk::Label {
                                set_label: &crate::i18n::markup_tr("Filter:"),
                                add_css_class: "caption",
                                set_opacity: 0.6,
                            },
                            // Chips are built imperatively in update.rs via rebuild_filter_bar()
                            // whenever SetExtensionFilter / ClearExtensionFilter is handled.
                        }
                    },

                    /// Main scrollable viewport for the file grid.
                    #[name = "main_paned"]
                    #[wrap(Some)]
                    set_content = &gtk::Paned {
                        set_orientation: gtk::Orientation::Vertical,
                        set_vexpand: true,
                        set_hexpand: true,
                        set_wide_handle: true,
                        set_shrink_end_child: true,
                        set_shrink_start_child: false,

                        #[wrap(Some)]
                        set_start_child: content_box = &gtk::Box {
                            set_orientation: gtk::Orientation::Vertical,
                            set_vexpand: true,

                            #[local_ref]
                            toast_overlay -> adw::ToastOverlay {
                                #[name = "grid_overlay"]
                                gtk::Overlay {
                                    set_vexpand: true,
                                    set_widget_name: crate::utils::helpers::GRID_OVERLAY_NAME,

                                    #[wrap(Some)]
                                    set_child: tab_view_container = &gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_vexpand: true,
                                        set_hexpand: true,

                                        /// Scroll event controller for UI zooming (Ctrl + Scroll).
                                        add_controller = gtk::EventControllerScroll {
                                            set_flags: gtk::EventControllerScrollFlags::VERTICAL,
                                            set_propagation_phase: gtk::PropagationPhase::Capture,
                                            connect_scroll[sender] => move |ctrl, _, dy| {
                                                let modifiers = ctrl.current_event_state();
                                                if modifiers.contains(gdk::ModifierType::CONTROL_MASK) {
                                                    sender.input(AppMsg::View(ViewMsg::Zoom(dy)));
                                                    return glib::Propagation::Stop;
                                                }
                                                glib::Propagation::Proceed
                                            }
                                        },

                                        /// Secondary click controller for context menu spawning.
                                        add_controller = gtk::GestureClick {
                                            set_button: 3,
                                            connect_pressed[sender] => move |gesture, _, x, y| {
                                                if let Some(widget) = gesture.widget() {
                                                    if let Some(picked) = widget.pick(x, y, gtk::PickFlags::DEFAULT) {
                                                        let mut current: Option<gtk::Widget> = Some(picked);
                                                        while let Some(w) = current {
                                                            let name = w.widget_name().to_string();
                                                            if name.starts_with('/') || name.starts_with("trash://") {
                                                                break;
                                                            }
                                                            current = w.parent();
                                                        }
                                                    }
                                                    sender.input(AppMsg::Actions(ActionsMsg::PrepareContextMenu(x, y, None)));
                                                }
                                            }
                                        },
                                    },

                                    /// Lock overlay shown when the current archive requires a password.
                                    add_overlay = &gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_halign: gtk::Align::Center,
                                        set_valign: gtk::Align::Center,
                                        set_spacing: 12,
                                        set_can_target: false,
                                        #[watch]
                                        set_margin_start: 24 + model.side_margins().0,
                                        #[watch]
                                        set_margin_end: 24 + model.side_margins().1,
                                        #[watch]
                                        set_visible: model.archive.locked,

                                        gtk::Image {
                                            set_icon_name: Some("flux-changes-prevent-symbolic"),
                                            set_pixel_size: 64,
                                            add_css_class: "dim-label",
                                        },

                                        gtk::Label {
                                            set_label: &crate::i18n::markup_tr("Archive is password-protected"),
                                            add_css_class: "title-3",
                                        },

                                        gtk::Label {
                                            set_label: &crate::i18n::markup_tr("Enter the password to browse its contents."),
                                            add_css_class: "dim-label",
                                        },
                                    },

                                    // No Results Found status page shown when search/filter returns nothing.
                                    add_overlay = &adw::StatusPage {
                                        set_icon_name: Some("flux-system-search-symbolic"),
                                        set_title: &crate::i18n::markup_tr("No Results Found"),
                                        set_description: Some(&crate::i18n::markup_tr("No matching files found in this location.")),
                                        set_vexpand: true,
                                        set_hexpand: true,
                                        set_halign: gtk::Align::Fill,
                                        set_valign: gtk::Align::Fill,
                                        set_can_target: false,
                                        #[watch]
                                        set_margin_start: model.side_margins().0,
                                        #[watch]
                                        set_margin_end: model.side_margins().1,
                                        #[watch]
                                        set_visible: model.tabs.get(model.active_tab_index).map(|t| t.files.is_empty()).unwrap_or(true)
                                            && !model.is_loading
                                            && !model.search.content_searching
                                            && !model.archive.locked
                                            && (
                                                model.header_view == constants::VIEW_SEARCH
                                                || model.header_view == constants::VIEW_FILTER
                                                || model.search.last_was_advanced
                                                || !model.filter.is_empty()
                                                || model.filters.extension.is_some()
                                            ),
                                    },

                                    /// Loading overlay spinner for slow directories/archives.
                                    add_overlay = &gtk::Spinner {
                                        set_halign: gtk::Align::Center,
                                        set_valign: gtk::Align::Center,
                                        set_size_request: (48, 48),
                                        set_spinning: true,
                                        #[watch]
                                        set_margin_start: model.side_margins().0,
                                        #[watch]
                                        set_margin_end: model.side_margins().1,
                                        #[watch]
                                        set_visible: model.is_loading,
                                    },
                                }
                            },
                        },

                        #[wrap(Some)]
                        set_end_child: terminal_revealer = &gtk::Revealer {
                            set_transition_type: gtk::RevealerTransitionType::SlideUp,
                            set_transition_duration: 150,
                            #[watch]
                            set_reveal_child: model.term.visible,
                            #[watch]
                            set_visible: model.term.visible,
                        },

                        /// Global drop handler for cross-instance and external file transfers.
                        add_controller = gtk::DropTarget {
                            set_types: &[gdk::FileList::static_type()],
                            set_actions: gdk::DragAction::MOVE | gdk::DragAction::COPY,

                            connect_drop[sender, current_path = model.current_path.clone()] => move |gesture, value, x, y| {
                                if let Ok(file_list) = value.get::<gdk::FileList>() {
                                    let source_paths: Vec<PathBuf> = file_list.files()
                                        .iter()
                                        .map(|f| f.path().unwrap_or_default())
                                        .collect();

                                    let mut dest_path = current_path.clone();
                                    if let Some(widget) = gesture.widget() {
                                        if let Some(picked) = widget.pick(x, y, gtk::PickFlags::DEFAULT) {
                                            let mut curr: Option<gtk::Widget> = Some(picked);
                                            while let Some(w) = curr {
                                                let name = w.widget_name().to_string();
                                                if name.starts_with('/') {
                                                    let p = PathBuf::from(name);
                                                    if p.is_dir() { dest_path = p; }
                                                    break;
                                                }
                                                curr = w.parent();
                                            }
                                        }
                                    }

                                    sender.input(AppMsg::FileOps(FileOpsMsg::HandleExternalDrop { source_paths, dest_path }));
                                    return true;
                                }
                                false
                            },
                        },
                    },

                    /// Selection status bar at the bottom of the main content view.
                    #[name = "status_bar"]
                    add_bottom_bar = &gtk::Box {
                        #[watch]
                        set_visible: model.statusbar_visible && !model.panels.preview.visible && !model.auto_hidden_statusbar,
                        add_css_class: "selection-status",

                        /// Selection information & child count
                        gtk::Label {
                            #[watch]
                            set_label: &model.selection_status,
                            add_css_class: "caption",
                            set_halign: gtk::Align::Start,
                            set_hexpand: true,
                            // Ellipsize so a long path/selection string never
                            // stretches the status bar and resizes the window.
                            set_ellipsize: gtk::pango::EllipsizeMode::End,
                        },

                        /// Navigate mode chip, visible only while the mode is on, click leaves it.
                        gtk::Button {
                            #[watch]
                            set_visible: model.navigate.is_some(),
                            #[watch]
                            set_label: &model.navigate_chip_label(),
                            set_tooltip_text: Some(&crate::i18n::markup_tr("Navigate mode: type to jump to a folder. Click or press Esc to leave")),
                            add_css_class: "flat",
                            add_css_class: "navigate-chip",
                            set_valign: gtk::Align::Center,
                            connect_realize => |w| FluxApp::set_cursor_pointer(w.as_ref(), true),
                            connect_clicked => AppMsg::Navigation(NavigationMsg::ToggleNavigateMode),
                        },

                        /// Visual indicator for background task completion
                        gtk::ProgressBar {
                            #[watch]
                            set_visible: model.task_queue.summary().is_some(),
                            #[watch]
                            set_fraction: model.task_queue.summary().map(|(_, _, pct)| pct).unwrap_or(0.0),
                            set_halign: gtk::Align::Center,
                            set_valign: gtk::Align::Center,
                            set_width_request: 140,
                        },

                        /// ─── Show Progress button ────────────────────────────────
                        gtk::Button {
                            #[watch]
                            set_visible: model.show_transfer_button(),
                            set_icon_name: "flux-dialog-information-symbolic",
                            set_label: crate::i18n::tr(" Show Progress").as_str(),
                            set_tooltip_text: Some(crate::i18n::tr("Open transfer progress dialog").as_str()),
                            add_css_class: "flat",
                            connect_clicked => AppMsg::Transfer(TransferMsg::ShowTransferDialog),
                        },

                        /// Cancel button, visible only while transfers are in flight.
                        gtk::Button {
                            #[watch]
                            set_visible: model.task_queue.summary().is_some(),
                            set_icon_name: "flux-process-stop-symbolic",
                            set_tooltip_text: Some(&crate::i18n::markup_tr("Cancel all transfers")),
                            add_css_class: constants::DESTRUCTIVE_ACTION_CLASS,
                            set_valign: gtk::Align::Center,
                            connect_realize => |w| FluxApp::set_cursor_pointer(w.as_ref(), true),
                            connect_clicked => AppMsg::Tasks(TasksMsg::CancelAllTasks),
                        },

                        /// Filter & Volume free disk space
                        gtk::Label {
                            #[watch]
                            set_label: &crate::utils::helpers::format_right_status(
                                &model.current_path,
                                model.filters.extension.as_deref(),
                                model.filters.mode,
                                model.filters.mime.as_deref().map(|m| {
                                    (
                                        m,
                                        model
                                            .tabs
                                            .get(model.active_tab_index)
                                            .map(|t| t.files.len() as usize)
                                            .unwrap_or(0),
                                    )
                                }),
                            ),
                            add_css_class: "caption",
                            add_css_class: "dim-label",
                            set_halign: gtk::Align::End,
                        },

                        /// Active sort state indicator
                        gtk::Label {
                            #[watch]
                            set_label: &model.sort_status(),
                            add_css_class: "caption",
                            add_css_class: "dim-label",
                            set_halign: gtk::Align::End,
                        }
                    },
                },

                /// Right search panel revealer (lazy initialized).
                #[name = "search_panel_revealer"]
                panel_revealer(Some(PANEL_TRANSITION_MS)) -> gtk::Revealer {},

                /// Right tag panel revealer (lazy initialized).
                #[name = "tag_panel_revealer"]
                panel_revealer(Some(PANEL_TRANSITION_MS)) -> gtk::Revealer {},

                /// Right git diff panel revealer (lazy initialized).
                #[name = "diff_panel_revealer"]
                panel_revealer(None) -> gtk::Revealer {},

                /// Right location panel revealer (lazy initialized).
                #[name = "location_panel_revealer"]
                panel_revealer(Some(PANEL_TRANSITION_MS)) -> gtk::Revealer {},

                /// Right connect-to-server panel revealer (lazy initialized).
                #[name = "connect_panel_revealer"]
                panel_revealer(Some(PANEL_TRANSITION_MS)) -> gtk::Revealer {},

                /// Right peek-preview panel revealer (lazy initialized).
                #[name = "preview_panel_revealer"]
                panel_revealer(Some(PANEL_TRANSITION_MS)) -> gtk::Revealer {},

                /// Right contextual-actions panel revealer (lazy initialized).
                #[name = "actions_panel_revealer"]
                panel_revealer(Some(PANEL_TRANSITION_MS)) -> gtk::Revealer {},

                /// Right Quick List panel revealer (lazy initialized).
                #[name = "quick_list_panel_revealer"]
                panel_revealer(Some(PANEL_TRANSITION_MS)) -> gtk::Revealer {},

                /// Right terminal panel revealer (lazy initialized).
                #[name = "terminal_panel_revealer"]
                panel_revealer(Some(PANEL_TRANSITION_MS)) -> gtk::Revealer {},

                /// Right file Properties panel revealer (lazy initialized).
                #[name = "properties_panel_revealer"]
                panel_revealer(Some(PANEL_TRANSITION_MS)) -> gtk::Revealer {},
            } -> { set_name: "fm" },

            /// Host for the full-window terminal, empty until it is first used.
            #[name = "fullscreen_terminal_box"]
            add_child = &gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_spacing: 0,
                set_hexpand: true,
                set_vexpand: true,
            } -> { set_name: "terminal" },
            }
        }
    }

    async fn update(&mut self, message: Self::Input, sender: AsyncComponentSender<Self>) {
        self.handle_update(message, sender);
        self.persist_open_tabs();
    }

    fn shutdown(&mut self, _widgets: &mut Self::Widgets, _output: relm4::Sender<Self::Output>) {
        self.save_open_tabs();
    }

    /// Initializes the Flux application component, setting up state, UI widgets, and system monitors.
    async fn init(
        init: Self::Init,
        root: Self::Root,
        sender: AsyncComponentSender<Self>,
    ) -> AsyncComponentParts<Self> {
        let crate::domain::model::AppInit {
            start_path,
            open_archive,
            quick_list,
            tag_search,
            opts,
        } = init;
        let quick_list_from_cli = quick_list.is_some();
        crate::hit!("view::init");

        let (mut model, breadcrumb_box) = FluxApp::init_components(
            start_path,
            quick_list,
            tag_search,
            opts.no_sidebar,
            opts.no_header,
            opts.no_statusbar,
            &root,
            sender.clone(),
        )
        .await;
        let preview = opts.preview;
        model.preview.startup = preview;
        let toast_overlay = &model.toast_overlay;
        // No probe here: view_output!() must stay a bare `let` for the macro.
        // Its cost shows up as the self time of `view::init`.
        let widgets = view_output!();

        {
            crate::hit!("view::init:post_widgets");
            Self::attach_tabs_and_header(&mut model, &widgets, &sender);
            {
                crate::hit!("view::init:lock_focus_root");
                Self::lock_header_focus(root.upcast_ref::<gtk::Widget>());
            }
            {
                crate::hit!("view::init:lock_focus_header");
                Self::lock_header_focus(widgets.header_bar.upcast_ref::<gtk::Widget>());
            }
            Self::setup_sidebar_resize(&model, &widgets, &sender);
            Self::setup_pin_zone(&widgets, &sender);
            Self::setup_sidebar_context_menu(&widgets, &sender);
            Self::store_widget_refs(&mut model, &widgets, &sender);
            Self::setup_input_controllers(&model, &widgets, &root, &sender);
            Self::setup_window(&model, &widgets, &root);
            fit_view_switch(
                &widgets.header_bar,
                &widgets.view_slot,
                &widgets.view_button,
                &widgets.sort_label,
            );
            Self::setup_resize_guard(&model, &widgets, &root, &sender);
            Self::schedule_startup_tasks(&model, &sender, open_archive);
        }

        // CLI `--preview`: open the wide preview panel as soon as the window exists,
        // instead of waiting for the folder to finish loading.
        if preview {
            let s = sender.clone();
            gtk::glib::idle_add_local_once(move || {
                s.input(crate::domain::model::AppMsg::Preview(
                    crate::domain::model::PreviewMsg::StartupPreview,
                ));
            });
        }

        // A list given on the command line is shown at once. A restored one
        // waits for Ctrl+Shift+Q.
        if quick_list_from_cli {
            let s = sender.clone();
            gtk::glib::idle_add_local_once(move || {
                s.input(crate::domain::model::AppMsg::QuickList(
                    crate::domain::model::QuickListMsg::ToggleQuickListPanel,
                ));
            });
        }

        AsyncComponentParts { model, widgets }
    }
}
