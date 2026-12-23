use super::actions;
use crate::i18n::tr;
use crate::ui::FileItem;
use crate::utils::media::{decode_to_pixbuf, get_mime_type};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::io::Read;
use std::path::Path;

const IMAGE_SIZE: i32 = 640;
const TEXT_BYTES: u64 = 4096;
const TEXT_LINES: usize = 14;

struct Loaded {
    kind: String,
    text: Option<String>,
    image: Option<gdk::Texture>,
    actions: Vec<actions::Entry>,
}

/// The column shown for a selected file: a small preview, its basic facts
/// and the actions of its secondary menu.
pub fn build(item: &FileItem) -> gtk::Widget {
    let icon = gtk::Image::from_gicon(&item.icon);
    icon.set_pixel_size(96);
    let preview = gtk::Box::new(gtk::Orientation::Vertical, 0);
    match &item.thumbnail {
        Some(texture) => preview.append(&picture(texture)),
        None => preview.append(&icon),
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
        fact(&facts, 2, &tr("Modified"), &modified);
    }

    let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
    content.add_css_class("flux-column-details");
    content.append(&preview);
    content.append(&name);
    content.append(&facts);

    let has_thumbnail = item.thumbnail.is_some();
    let path = item.path.clone();
    let (preview, kind) = (preview.downgrade(), kind.downgrade());
    let parent = content.downgrade();
    glib::spawn_future_local(async move {
        let file = path.clone();
        let Ok(loaded) = gio::spawn_blocking(move || load(&file, !has_thumbnail)).await else {
            return;
        };
        let (Some(preview), Some(kind)) = (preview.upgrade(), kind.upgrade()) else {
            return;
        };
        kind.set_label(&loaded.kind);
        if let (Some(parent), false) = (parent.upgrade(), loaded.actions.is_empty()) {
            parent.append(&actions::build(&path, &loaded.actions));
        }
        let widget: Option<gtk::Widget> = match (loaded.image, loaded.text) {
            (Some(texture), _) => Some(picture(&texture).upcast()),
            (None, Some(text)) if !has_thumbnail => Some(snippet(&text).upcast()),
            _ => None,
        };
        if let Some(widget) = widget {
            while let Some(child) = preview.first_child() {
                preview.remove(&child);
            }
            preview.append(&widget);
        }
    });

    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .hexpand(true)
        .width_request(280)
        .child(&content)
        .build()
        .upcast()
}

fn load(path: &Path, want_image: bool) -> Loaded {
    let mime = get_mime_type(path);
    let is_image = mime.starts_with("image/");
    let image = (is_image && want_image)
        .then(|| decode_to_pixbuf(path, IMAGE_SIZE))
        .flatten()
        .map(|pixbuf| gdk::Texture::for_pixbuf(&pixbuf));
    let text = if is_image || mime.starts_with("video/") || mime.starts_with("audio/") {
        None
    } else {
        read_text(path)
    };
    Loaded {
        kind: gio::content_type_get_description(&mime).to_string(),
        actions: actions::load(&mime),
        text,
        image,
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

fn picture(texture: &gdk::Texture) -> gtk::Picture {
    gtk::Picture::builder()
        .paintable(texture)
        .content_fit(gtk::ContentFit::ScaleDown)
        .height_request(240)
        .build()
}

fn snippet(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["flux-column-snippet"])
        .build()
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
