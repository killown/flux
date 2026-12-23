use super::actions;
use super::stage::Stage;
use crate::i18n::tr;
use crate::ui::FileItem;
use crate::utils::media::{decode_preview, displayed_size, get_mime_type};
use adw::prelude::*;
use gtk::{gio, glib};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

/// Long side of the sharp preview, in pixels.
const PREVIEW_SIZE: u32 = 1920;
/// Skips decoding files the arrow keys only pass by.
const PREVIEW_DELAY: Duration = Duration::from_millis(100);
const TEXT_BYTES: u64 = 16 * 1024;
const TEXT_LINES: usize = 200;
/// From this width on the preview sits beside the details.
const WIDE: f64 = 680.0;
const SIDE_WIDTH: i32 = 340;

struct Loaded {
    kind: String,
    is_image: bool,
    size: Option<(u32, u32)>,
    text: Option<String>,
    actions: Vec<actions::Entry>,
}

/// The column shown for a selected file: a preview, its basic facts and the actions of
/// its secondary menu. The preview is beside the rest, or above it when there is little room.
pub fn build(item: &FileItem) -> gtk::Widget {
    let stage = Stage::new();
    match &item.thumbnail {
        Some(texture) => stage.show_thumbnail(texture, None),
        None => stage.show_icon(&item.icon),
    }

    let name = gtk::Label::builder()
        .label(&item.name)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .selectable(false)
        .css_classes(["title-4"])
        .build();

    let facts = gtk::Grid::builder()
        .column_spacing(16)
        .row_spacing(6)
        .build();
    let kind = fact(&facts, 0, &tr("Type"), "…");
    fact(&facts, 1, &tr("Size"), &glib::format_size(item.size));
    if let Some(modified) = modified(item.mtime) {
        fact(&facts, 3, &tr("Modified"), &modified);
    }

    let info = gtk::Box::new(gtk::Orientation::Vertical, 14);
    info.add_css_class("flux-column-details");
    info.append(&name);
    info.append(&facts);

    let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
    layout.append(&stage.root);
    let side = adw::Clamp::builder().child(&info).build();
    layout.append(&side);
    set_wide(&layout, &stage, &side, false);

    let thumbnail = item.thumbnail.clone();
    let path = item.path.clone();
    let (weak_stage, kind) = (stage.downgrade(), kind.downgrade());
    let (info, facts) = (info.downgrade(), facts.downgrade());
    glib::spawn_future_local(async move {
        let file = path.clone();
        let Ok(loaded) = gio::spawn_blocking(move || load(&file)).await else {
            return;
        };
        {
            let (Some(stage), Some(kind), Some(info), Some(facts)) = (
                weak_stage.upgrade(),
                kind.upgrade(),
                info.upgrade(),
                facts.upgrade(),
            ) else {
                return;
            };
            kind.set_label(&loaded.kind);
            if let Some((w, h)) = loaded.size {
                fact(&facts, 2, &tr("Dimensions"), &format!("{w} × {h}"));
            }
            if !loaded.actions.is_empty() {
                info.append(&actions::build(&path, &loaded.actions));
            }
            match (&thumbnail, &loaded.text) {
                (Some(texture), _) => stage.show_thumbnail(texture, loaded.size),
                (None, Some(text)) => stage.show_text(text),
                _ => {}
            }
        }
        if !loaded.is_image {
            return;
        }
        glib::timeout_future(PREVIEW_DELAY).await;
        if weak_stage.upgrade().is_none() {
            return;
        }
        let image = gio::spawn_blocking(move || decode_preview(&path, PREVIEW_SIZE)).await;
        if let (Ok(Some(texture)), Some(stage)) = (image, weak_stage.upgrade()) {
            stage.show_image(&texture, loaded.size);
        }
    });

    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&layout)
        .build();
    let bin = adw::BreakpointBin::builder()
        .width_request(280)
        .height_request(200)
        .hexpand(true)
        .child(&scroller)
        .build();
    let wide = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MinWidth,
        WIDE,
        adw::LengthUnit::Px,
    ));
    wide.connect_apply({
        let (layout, stage, side) = (layout.clone(), stage.clone(), side.clone());
        move |_| set_wide(&layout, &stage, &side, true)
    });
    wide.connect_unapply(move |_| set_wide(&layout, &stage, &side, false));
    bin.add_breakpoint(wide);
    bin.upcast()
}

fn set_wide(layout: &gtk::Box, stage: &Stage, side: &adw::Clamp, wide: bool) {
    layout.set_orientation(if wide {
        gtk::Orientation::Horizontal
    } else {
        gtk::Orientation::Vertical
    });
    stage.set_wide(wide);
    // A clamp keeps its child in the middle, so without room to spare it fills the width.
    let width = if wide { SIDE_WIDTH } else { WIDE as i32 };
    side.set_maximum_size(width);
    side.set_tightening_threshold(width);
    side.set_width_request(if wide { SIDE_WIDTH } else { -1 });
    side.set_valign(if wide {
        gtk::Align::Start
    } else {
        gtk::Align::Fill
    });
}

fn load(path: &Path) -> Loaded {
    let mime = get_mime_type(path);
    let is_image = mime.starts_with("image/");
    let text = if is_image || mime.starts_with("video/") || mime.starts_with("audio/") {
        None
    } else {
        read_text(path)
    };
    Loaded {
        kind: gio::content_type_get_description(&mime).to_string(),
        actions: actions::load(&mime),
        is_image,
        size: is_image.then(|| displayed_size(path)).flatten(),
        text,
    }
}

fn read_text(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    // Opening a pipe would block until something writes to it.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    std::fs::File::open(path)
        .ok()?
        .take(TEXT_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        // The cut can land in the middle of a character.
        Err(e) if e.error_len().is_none() => std::str::from_utf8(&bytes[..e.valid_up_to()]).ok()?,
        Err(_) => return None,
    };
    if text.trim().is_empty() || text.contains('\0') {
        return None;
    }
    let lines: Vec<&str> = text.lines().take(TEXT_LINES).collect();
    Some(lines.join("\n").replace('\t', "    "))
}

fn modified(mtime: i64) -> Option<String> {
    glib::DateTime::from_unix_local(mtime)
        .ok()
        .filter(|_| mtime > 0)?
        .format("%Y-%m-%d %H:%M")
        .ok()
        .map(Into::into)
}

fn fact(grid: &gtk::Grid, row: i32, title: &str, value: &str) -> gtk::Label {
    let title = gtk::Label::builder()
        .label(title)
        .xalign(0.0)
        .yalign(0.0)
        .css_classes(["dim-label"])
        .build();
    let value = gtk::Label::builder()
        .label(value)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .build();
    grid.attach(&title, 0, row, 1, 1);
    grid.attach(&value, 1, row, 1, 1);
    value
}
