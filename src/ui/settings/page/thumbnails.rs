use crate::domain::model::{AppMsg, Config, ThumbnailsMsg};
use adw::prelude::*;
use relm4::prelude::*;

pub fn build(config: &Config) -> adw::PreferencesPage {
    crate::hit!("build");
    relm4::view! {
        page = adw::PreferencesPage {
            set_title: &crate::i18n::markup_tr("Thumbnails"),
            set_icon_name: Some("flux-image-x-generic-symbolic"),

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Preview Settings"),
                set_description: Some(&crate::i18n::markup_tr("Enable or disable thumbnail generation for different file types")),
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Enable Thumbnails"),
                    set_subtitle: &crate::i18n::markup_tr("Show previews for supported file types"),
                    set_active: config.ui.show_thumbnails,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetShowThumbnails(switch.is_active())));
                        }
                    }
                },
                add = &adw::ActionRow {
                    set_title: &crate::i18n::markup_tr("Thumbnail Size"),
                    set_subtitle: &crate::i18n::markup_tr("Target resolution for media previews (higher values increase memory usage)"),
                    set_sensitive: config.ui.show_thumbnails,
                    add_suffix = &gtk::DropDown {
                        set_valign: gtk::Align::Center,
                        set_model: Some(&{
                            let sl = gtk::StringList::new(&[]);
                            for sz in [16, 24, 32, 48, 64, 96, 128, 144, 160, 192, 256, 384, 512, 768] {
                                sl.append(&format!("{} px", sz));
                            }
                            sl
                        }),
                        set_selected: {
                            const SIZES: &[i32] = &[16, 24, 32, 48, 64, 96, 128, 144, 160, 192, 256, 384, 512, 768];
                            SIZES.iter()
                                .position(|&sz| sz == config.ui.thumbnail_size)
                                .unwrap_or(10) as u32
                        },
                        connect_selected_notify => move |drop| {
                            const SIZES: &[i32] = &[16, 24, 32, 48, 64, 96, 128, 144, 160, 192, 256, 384, 512, 768];
                            let idx = drop.selected() as usize;
                            if let Some(&size) = SIZES.get(idx) {
                                if let Some(s) = crate::infra::SENDER.get() {
                                    let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetThumbnailSize(size)));
                                }
                            }
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Lazy Thumbnails"),
                    set_subtitle: &crate::i18n::markup_tr("Generate thumbnails only for items in view"),
                    set_sensitive: config.ui.show_thumbnails,
                    set_active: config.ui.lazy_thumbnails && config.ui.show_thumbnails,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetLazyThumbnails(switch.is_active())));
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Cache Thumbnails in Zip Files"),
                    set_subtitle: &crate::i18n::markup_tr("Store thumbnails in a hidden .flux-cache folder inside each zip you browse, so it opens faster next time. This modifies the zip file"),
                    set_sensitive: config.ui.show_thumbnails,
                    set_active: config.ui.archive_thumbnail_cache,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetArchiveThumbnailCache(switch.is_active())));
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Autoplay Video Previews"),
                    set_subtitle: &crate::i18n::markup_tr("Play a muted preview when a single video card is selected"),
                    set_sensitive: config.ui.show_thumbnails,
                    set_active: config.ui.autoplay_video_previews,
                    connect_active_notify => move |row| {
                        let state = row.is_active();
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetAutoplayVideoPreviews(state)));
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Images"),
                    set_subtitle: &crate::i18n::markup_tr("PNG, JPG, GIF, WebP, AVIF, HEIC, BMP, TIFF, SVG"),
                    set_sensitive: config.ui.show_thumbnails,
                    set_active: config.ui.thumbnail_types.images && config.ui.show_thumbnails,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetThumbnailType {
                                type_name: "images".to_string(),
                                enabled: switch.is_active()
                            }));
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Videos"),
                    set_subtitle: &crate::i18n::markup_tr("MP4, MKV, WebM, AVI, MOV, FLV, WMV"),
                    set_sensitive: config.ui.show_thumbnails,
                    set_active: config.ui.thumbnail_types.videos && config.ui.show_thumbnails,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetThumbnailType {
                                type_name: "videos".to_string(),
                                enabled: switch.is_active()
                            }));
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Fonts"),
                    set_subtitle: &crate::i18n::markup_tr("TTF, OTF, WOFF, WOFF2, TTC"),
                    set_sensitive: config.ui.show_thumbnails,
                    set_active: config.ui.thumbnail_types.fonts && config.ui.show_thumbnails,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetThumbnailType {
                                type_name: "fonts".to_string(),
                                enabled: switch.is_active()
                            }));
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("PDF Documents"),
                    set_subtitle: &crate::i18n::markup_tr("Portable Document Format files"),
                    set_sensitive: config.ui.show_thumbnails,
                    set_active: config.ui.thumbnail_types.pdfs && config.ui.show_thumbnails,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetThumbnailType {
                                type_name: "pdfs".to_string(),
                                enabled: switch.is_active()
                            }));
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Windows Executables"),
                    set_subtitle: &crate::i18n::markup_tr("EXE"),
                    set_sensitive: config.ui.show_thumbnails,
                    set_active: config.ui.thumbnail_types.executables && config.ui.show_thumbnails,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetThumbnailType {
                                type_name: "executables".to_string(),
                                enabled: switch.is_active()
                            }));
                        }
                    }
                },
                add = &adw::SwitchRow {
                    set_title: &crate::i18n::markup_tr("Audio"),
                    set_subtitle: &crate::i18n::markup_tr("MP3, FLAC, M4A, OGG, WAV (embedded album art)"),
                    set_sensitive: config.ui.show_thumbnails,
                    set_active: config.ui.thumbnail_types.audio && config.ui.show_thumbnails,
                    connect_active_notify => move |switch| {
                        if let Some(s) = crate::infra::SENDER.get() {
                            let _ = s.send(AppMsg::Thumbnails(ThumbnailsMsg::SetThumbnailType {
                                type_name: "audio".to_string(),
                                enabled: switch.is_active()
                            }));
                        }
                    }
                },
            },

            add = &adw::PreferencesGroup {
                set_title: &crate::i18n::markup_tr("Preview Examples"),
                set_description: Some(&crate::i18n::markup_tr("How thumbnails will appear in the file grid")),
                add = &gtk::Box {
                    set_orientation: gtk::Orientation::Horizontal,
                    set_halign: gtk::Align::Center,
                    set_spacing: 24,
                    set_margin_all: 12,

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_halign: gtk::Align::Center,
                        set_spacing: 6,
                        gtk::Image {
                            set_icon_name: Some("flux-image-x-generic-symbolic"),
                            set_pixel_size: 64,
                            set_opacity: if config.ui.thumbnail_types.images && config.ui.show_thumbnails { 1.0 } else { 0.3 },
                        },
                        gtk::Label {
                            set_label: &crate::i18n::markup_tr("Image"),
                            set_css_classes: &["caption", "dim-label"],
                        },
                        gtk::Label {
                            set_label: if config.ui.thumbnail_types.images && config.ui.show_thumbnails { "✓" } else { "✗" },
                            set_css_classes: &["caption"],
                            set_halign: gtk::Align::Center,
                            add_css_class: if config.ui.thumbnail_types.images && config.ui.show_thumbnails { "success" } else { "dim-label" },
                        },
                    },

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_halign: gtk::Align::Center,
                        set_spacing: 6,
                        gtk::Image {
                            set_icon_name: Some("flux-video-x-generic-symbolic"),
                            set_pixel_size: 64,
                            set_opacity: if config.ui.thumbnail_types.videos && config.ui.show_thumbnails { 1.0 } else { 0.3 },
                        },
                        gtk::Label {
                            set_label: &crate::i18n::markup_tr("Video"),
                            set_css_classes: &["caption", "dim-label"],
                        },
                        gtk::Label {
                            set_label: if config.ui.thumbnail_types.videos && config.ui.show_thumbnails { "✓" } else { "✗" },
                            set_css_classes: &["caption"],
                            set_halign: gtk::Align::Center,
                            add_css_class: if config.ui.thumbnail_types.videos && config.ui.show_thumbnails { "success" } else { "dim-label" },
                        },
                    },

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_halign: gtk::Align::Center,
                        set_spacing: 6,
                        gtk::Image {
                            set_icon_name: Some("flux-font-x-generic-symbolic"),
                            set_pixel_size: 64,
                            set_opacity: if config.ui.thumbnail_types.fonts && config.ui.show_thumbnails { 1.0 } else { 0.3 },
                        },
                        gtk::Label {
                            set_label: &crate::i18n::markup_tr("Font"),
                            set_css_classes: &["caption", "dim-label"],
                        },
                        gtk::Label {
                            set_label: if config.ui.thumbnail_types.fonts && config.ui.show_thumbnails { "✓" } else { "✗" },
                            set_css_classes: &["caption"],
                            set_halign: gtk::Align::Center,
                            add_css_class: if config.ui.thumbnail_types.fonts && config.ui.show_thumbnails { "success" } else { "dim-label" },
                        },
                    },

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_halign: gtk::Align::Center,
                        set_spacing: 6,
                        gtk::Image {
                            set_icon_name: Some("flux-application-pdf-symbolic"),
                            set_pixel_size: 64,
                            set_opacity: if config.ui.thumbnail_types.pdfs && config.ui.show_thumbnails { 1.0 } else { 0.3 },
                        },
                        gtk::Label {
                            set_label: &crate::i18n::markup_tr("PDF"),
                            set_css_classes: &["caption", "dim-label"],
                        },
                        gtk::Label {
                            set_label: if config.ui.thumbnail_types.pdfs && config.ui.show_thumbnails { "✓" } else { "✗" },
                            set_css_classes: &["caption"],
                            set_halign: gtk::Align::Center,
                            add_css_class: if config.ui.thumbnail_types.pdfs && config.ui.show_thumbnails { "success" } else { "dim-label" },
                        },
                    },

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_halign: gtk::Align::Center,
                        set_spacing: 6,
                        gtk::Image {
                            set_icon_name: Some("flux-application-x-executable-symbolic"),
                            set_pixel_size: 64,
                            set_opacity: if config.ui.thumbnail_types.executables && config.ui.show_thumbnails { 1.0 } else { 0.3 },
                        },
                        gtk::Label {
                            set_label: &crate::i18n::markup_tr("EXE"),
                            set_css_classes: &["caption", "dim-label"],
                        },
                        gtk::Label {
                            set_label: if config.ui.thumbnail_types.executables && config.ui.show_thumbnails { "✓" } else { "✗" },
                            set_css_classes: &["caption"],
                            set_halign: gtk::Align::Center,
                            add_css_class: if config.ui.thumbnail_types.executables && config.ui.show_thumbnails { "success" } else { "dim-label" },
                        },
                    },

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_halign: gtk::Align::Center,
                        set_spacing: 6,
                        gtk::Image {
                            set_icon_name: Some("flux-audio-x-generic-symbolic"),
                            set_pixel_size: 64,
                            set_opacity: if config.ui.thumbnail_types.audio && config.ui.show_thumbnails { 1.0 } else { 0.3 },
                        },
                        gtk::Label {
                            set_label: &crate::i18n::markup_tr("Audio"),
                            set_css_classes: &["caption", "dim-label"],
                        },
                        gtk::Label {
                            set_label: if config.ui.thumbnail_types.audio && config.ui.show_thumbnails { "✓" } else { "✗" },
                            set_css_classes: &["caption"],
                            set_halign: gtk::Align::Center,
                            add_css_class: if config.ui.thumbnail_types.audio && config.ui.show_thumbnails { "success" } else { "dim-label" },
                        },
                    },
                },
            },
        }
    }

    page
}
