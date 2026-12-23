use crate::domain::model::{
    AppMsg, Config, LoadingMsg, NavigationMsg, SearchMsg, SettingsMsg, ThumbnailsMsg,
};
use adw::prelude::*;
use relm4::prelude::*;

pub fn build(config: &Config) -> adw::PreferencesPage {
    crate::hit!("build");
    relm4::view! {
        page = adw::PreferencesPage {
            set_title: &crate::i18n::markup_tr("System"),
            set_icon_name: Some("flux-applications-system-symbolic"),

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Performance & Engine"),
                set_description: Some(&crate::i18n::markup_tr("Configure background worker limits and streaming chunk sizes")),
                add = &adw::SpinRow {
                    set_title: &crate::i18n::markup_tr("UI Batch Streaming Size"),
                    set_subtitle: &crate::i18n::markup_tr("Number of items appended per frame when loading directories"),
                    set_adjustment: Some(&gtk::Adjustment::new(
                        config.ui.loader_batch_size as f64,
                        10.0,
                        500.0,
                        10.0,
                        50.0,
                        0.0,
                    )),
                    set_numeric: true,
                    connect_value_notify => move |spin| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Loading(LoadingMsg::SetLoaderBatchSize(spin.value() as usize)));
                        }
                    }
                },
                add = &adw::SpinRow {
                    set_title: &crate::i18n::markup_tr("Thumbnail Workers"),
                    set_subtitle: &crate::i18n::markup_tr("Concurrent background threads used to render thumbnails"),
                    set_adjustment: Some(&gtk::Adjustment::new(
                        config.ui.thumbnail_threads as f64,
                        1.0,
                        16.0,
                        1.0,
                        2.0,
                        0.0,
                    )),
                    set_numeric: true,
                    connect_value_notify => move |spin| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetThumbnailThreads(spin.value() as usize)));
                        }
                    }
                },
            },

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Memory & Limits"),
                set_description: Some(&crate::i18n::markup_tr("Tune caching thresholds and search result cutoffs")),
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Fast File Indexing"),
                    set_subtitle: &crate::i18n::markup_tr("Build an SQLite FTS5 database to enable sub-millisecond filename searches"),
                    set_active: config.ui.enable_file_indexing,
                    connect_active_notify => |row| {
                        let state = row.is_active();
                        let mut cfg = crate::utils::load_config();
                        cfg.ui.enable_file_indexing = state;
                        crate::utils::save_config(&cfg);

                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Search(SearchMsg::SetEnableFileIndexing(state)));
                        }

                        if state {
                            crate::infra::search::indexer::build_home_index_async();
                        }
                    }
                },
                add = &adw::SpinRow {
                    set_title: &crate::i18n::markup_tr("Folder Cache Capacity"),
                    set_subtitle: &crate::i18n::markup_tr("Maximum number of recently visited folders kept in RAM (0 to disable)"),
                    set_adjustment: Some(&gtk::Adjustment::new(
                        config.ui.folder_cache_capacity as f64,
                        0.0,
                        30.0,
                        1.0,
                        5.0,
                        0.0,
                    )),
                    set_numeric: true,
                    connect_value_notify => move |spin| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Loading(LoadingMsg::SetFolderCacheCapacity(spin.value() as usize)));
                        }
                    }
                },
                add = &adw::SpinRow {
                    set_title: &crate::i18n::markup_tr("Max Search Results"),
                    set_subtitle: &crate::i18n::markup_tr("Maximum files indexed per filename/extension search run"),
                    set_adjustment: Some(&gtk::Adjustment::new(
                        config.ui.max_search_results as f64,
                        50.0,
                        50000.0,
                        50.0,
                        500.0,
                        0.0,
                    )),
                    set_numeric: true,
                    connect_value_notify => move |spin| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Search(SearchMsg::SetMaxSearchResults(spin.value() as usize)));
                        }
                    }
                },
                add = &adw::SpinRow {
                    set_title: &crate::i18n::markup_tr("Max Content Search Results"),
                    set_subtitle: &crate::i18n::markup_tr("Maximum number of matches to return (higher values may be slower)"),
                    set_adjustment: Some(&gtk::Adjustment::new(
                        config.ui.max_content_search_results as f64,
                        10.0, 5000.0, 10.0, 100.0, 0.0
                    )),
                    set_numeric: true,
                    connect_value_notify => move |spin| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Search(SearchMsg::SetMaxContentSearchResults(spin.value() as usize)));
                        }
                    }
                },
                add = &adw::SpinRow {
                    set_title: &crate::i18n::markup_tr("Navigation History Depth"),
                    set_subtitle: &crate::i18n::markup_tr("Maximum number of backward/forward directory jumps saved"),
                    set_adjustment: Some(&gtk::Adjustment::new(
                        config.ui.max_history as f64,
                        10.0,
                        500.0,
                        10.0,
                        50.0,
                        0.0,
                    )),
                    set_numeric: true,
                    connect_value_notify => move |spin| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Navigation(NavigationMsg::SetMaxHistory(spin.value() as usize)));
                        }
                    }
                },
            },

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Video Extraction (FFmpeg)"),
                set_description: Some(&crate::i18n::markup_tr("Configure video frame extraction and decoding options")),
                add = &adw::SpinRow {
                    set_title: &crate::i18n::markup_tr("Initial Frame Offset"),
                    set_subtitle: &crate::i18n::markup_tr("Timestamp in seconds into the video to capture thumbnail"),
                    set_adjustment: Some(&gtk::Adjustment::new(
                        config.ui.ffmpeg_seek_seconds,
                        0.0,
                        60.0,
                        0.5,
                        5.0,
                        0.0,
                    )),
                    set_digits: 1,
                    set_numeric: true,
                    connect_value_notify => move |spin| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetFfmpegSeekSeconds(spin.value())));
                        }
                    }
                },
                add = &adw::SpinRow {
                    set_title: &crate::i18n::markup_tr("FFmpeg Decoder Threads"),
                    set_subtitle: &crate::i18n::markup_tr("Threads allocated to each video frame capture task"),
                    set_adjustment: Some(&gtk::Adjustment::new(
                        config.ui.ffmpeg_threads as f64,
                        1.0,
                        8.0,
                        1.0,
                        2.0,
                        0.0,
                    )),
                    set_numeric: true,
                    connect_value_notify => move |spin| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetFfmpegThreads(spin.value() as usize)));
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Auto-Rotate Videos"),
                    set_subtitle: &crate::i18n::markup_tr("Rotate thumbnails based on container orientation metadata"),
                    set_active: config.ui.ffmpeg_auto_rotate,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetFfmpegAutoRotate(switch.is_active())));
                        }
                    }
                },
            },

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Desktop Integration"),
                set_description: Some(&crate::i18n::markup_tr("Options that connect Flux to the desktop shell")),
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Global Menu"),
                    set_subtitle: &crate::i18n::markup_tr("Publish the per-selection menu to the panel's global menu (applies after restart)"),
                    set_active: config.ui.export_global_menu,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Settings(SettingsMsg::SetExportGlobalMenu(switch.is_active())));
                        }
                    }
                },
            },
        }
    }

    page
}
