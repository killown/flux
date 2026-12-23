use gtk::prelude::*;
use gtk::{gdk, gio, glib, graphene};
use std::cell::Cell;
use std::rc::Rc;

/// Tallest a preview gets above the details.
const STACKED_HEIGHT: f64 = 400.0;
const UNLIMITED: i32 = i32::MAX / 2;

/// The preview area of the info column.
#[derive(Clone)]
pub struct Stage {
    pub root: adw::Clamp,
    wide: Rc<Cell<bool>>,
    stacked_width: Rc<Cell<i32>>,
}

pub struct WeakStage {
    root: glib::WeakRef<adw::Clamp>,
    wide: Rc<Cell<bool>>,
    stacked_width: Rc<Cell<i32>>,
}

impl WeakStage {
    pub fn upgrade(&self) -> Option<Stage> {
        Some(Stage {
            root: self.root.upgrade()?,
            wide: self.wide.clone(),
            stacked_width: self.stacked_width.clone(),
        })
    }
}

impl Stage {
    pub fn new() -> Self {
        let root = adw::Clamp::new();
        root.add_css_class("flux-column-stage");
        Self {
            root,
            wide: Rc::default(),
            stacked_width: Rc::new(Cell::new(UNLIMITED)),
        }
    }

    pub fn downgrade(&self) -> WeakStage {
        WeakStage {
            root: self.root.downgrade(),
            wide: self.wide.clone(),
            stacked_width: self.stacked_width.clone(),
        }
    }

    pub fn set_wide(&self, wide: bool) {
        self.wide.set(wide);
        self.root.set_hexpand(true);
        self.root.set_vexpand(wide);
        self.apply_limit();
    }

    pub fn show_icon(&self, icon: &gio::Icon) {
        let image = gtk::Image::from_gicon(icon);
        image.set_pixel_size(96);
        self.show(&image, UNLIMITED);
    }

    /// `size` is the size of the file it was made from, so the sharp image can replace it
    /// without a jump.
    pub fn show_thumbnail(&self, texture: &gdk::Texture, size: Option<(u32, u32)>) {
        let own = (texture.width() as u32, texture.height() as u32);
        // Thumbnails are too small to fill the column. Images get their sharp version.
        self.show_image(texture, size.or(Some((own.0 * 2, own.1 * 2))));
    }

    pub fn show_image(&self, texture: &gdk::Texture, size: Option<(u32, u32)>) {
        let (tw, th) = (f64::from(texture.width()), f64::from(texture.height()));
        let (w, h) = size
            .map(|(w, h)| (f64::from(w), f64::from(h)))
            // Some thumbnails are not rotated like the photo.
            .filter(|(w, h)| ((w / h) / (tw / th) - 1.0).abs() < 0.1)
            .unwrap_or((tw, th));

        // Reports the size of the file instead of the texture, it is never shown larger.
        let snapshot = gtk::Snapshot::new();
        snapshot.append_scaled_texture(
            texture,
            gtk::gsk::ScalingFilter::Trilinear,
            &graphene::Rect::new(0.0, 0.0, w as f32, h as f32),
        );
        let paintable = snapshot.to_paintable(Some(&graphene::Size::new(w as f32, h as f32)));
        let picture = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::ScaleDown)
            .height_request(h.min(160.0).min(240.0 * h / w) as i32)
            .build();
        picture.set_paintable(paintable.as_ref());
        self.show(&picture, w.min(STACKED_HEIGHT * w / h).ceil() as i32);
    }

    pub fn show_text(&self, text: &str) {
        let label = gtk::Label::builder()
            .label(text)
            .xalign(0.0)
            .yalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["flux-column-snippet"])
            .build();
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .min_content_height(120)
            .max_content_height(280)
            .child(&label)
            .build();
        self.show(&scroller, UNLIMITED);
    }

    fn show(&self, child: &impl IsA<gtk::Widget>, stacked_width: i32) {
        self.stacked_width.set(stacked_width.max(1));
        self.root.set_child(Some(child));
        self.apply_limit();
    }

    fn apply_limit(&self) {
        let limit = if self.wide.get() {
            UNLIMITED
        } else {
            self.stacked_width.get()
        };
        self.root.set_maximum_size(limit);
        self.root.set_tightening_threshold(limit);
    }
}
