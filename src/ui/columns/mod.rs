//! Column view. The tab's own grid is always the active column, the strip adds
//! its parent folders on the left and the selected item's contents on the right.

mod actions;
mod details;
mod pane;
mod resize;
mod stage;
mod strip;
mod thumbs;

pub use pane::ColumnRow;
pub use strip::{ColumnStrip, StripLayout};
pub(crate) use thumbs::Thumbs;

use crate::domain::model::{AppMsg, NavigationMsg};
use gtk::prelude::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const COLUMNS_CLASS: &str = "flux-columns";

thread_local! {
    static LAST_CLICK: RefCell<Option<(PathBuf, Instant)>> = const { RefCell::new(None) };
}

fn send(msg: AppMsg) {
    if let Some(sender) = crate::infra::SENDER.get() {
        let _ = sender.send(msg);
    }
}

fn note_click(path: PathBuf) {
    LAST_CLICK.with(|last| *last.borrow_mut() = Some((path, Instant::now())));
}

/// The first click on a side column turns it into the active one, so the second
/// click of a double-click lands on a different widget. The strip outlives both.
fn catch_double_click(strip: &gtk::Box) {
    let click = gtk::GestureClick::new();
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    click.connect_pressed(|click, presses, _, _| {
        if presses != 2 {
            return;
        }
        let limit = click
            .widget()
            .map_or(400, |w| w.settings().gtk_double_click_time().max(0));
        let limit = Duration::from_millis(limit as u64);
        let last = LAST_CLICK.with(|last| last.borrow_mut().take());
        if let Some((path, _)) = last.filter(|(_, at)| at.elapsed() < limit) {
            click.set_state(gtk::EventSequenceState::Claimed);
            open(path);
        }
    });
    strip.add_controller(click);
}

fn open(path: PathBuf) {
    let is_dir = path.is_dir();
    send(AppMsg::Navigation(NavigationMsg::ActivateItems(vec![(
        path, is_dir,
    )])));
}

/// True when `widget` sits inside a strip that is showing columns.
pub fn inside_columns(widget: &gtk::Widget) -> bool {
    let mut current = Some(widget.clone());
    while let Some(w) = current {
        if w.has_css_class(COLUMNS_CLASS) {
            return true;
        }
        current = w.parent();
    }
    false
}
