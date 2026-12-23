use super::send;
use crate::domain::model::{AppMsg, ViewMsg};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

pub const MIN_WIDTH: i32 = 120;
pub const MAX_WIDTH: i32 = 900;

/// Widths the user dragged this session, by folder, so a column keeps its size
/// when it moves between the side and the active slot.
pub type Widths = Rc<RefCell<HashMap<PathBuf, i32>>>;

/// The draggable edge on the right of `column`. `dir` tells which folder the
/// column shows at the moment.
pub fn edge(
    column: &impl IsA<gtk::Widget>,
    widths: &Widths,
    dir: impl Fn() -> PathBuf + 'static,
) -> gtk::Box {
    let edge = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    edge.add_css_class("flux-column-edge");
    edge.set_cursor_from_name(Some("col-resize"));

    let drag = gtk::GestureDrag::new();
    drag.set_propagation_phase(gtk::PropagationPhase::Capture);
    let start = Rc::new(Cell::new((0, 0.0)));

    // The edge moves while it is dragged, so the pointer is tracked in the
    // coordinates of the parent, which stays put.
    let pointer = |drag: &gtk::GestureDrag, x: f64| -> Option<f64> {
        let edge = drag.widget()?;
        let point = gtk::graphene::Point::new(x as f32, 0.0);
        Some(f64::from(edge.compute_point(&edge.parent()?, &point)?.x()))
    };

    let column = column.as_ref().downgrade();
    drag.connect_drag_begin({
        let (start, column) = (start.clone(), column.clone());
        move |drag, x, _| {
            drag.set_state(gtk::EventSequenceState::Claimed);
            if let (Some(column), Some(at)) = (column.upgrade(), pointer(drag, x)) {
                start.set((column.width(), at));
            }
        }
    });
    drag.connect_drag_update({
        let (start, column, widths) = (start.clone(), column.clone(), widths.clone());
        move |drag, dx, _| {
            let Some((x, _)) = drag.start_point() else {
                return;
            };
            if let (Some(column), Some(at)) = (column.upgrade(), pointer(drag, x + dx)) {
                let (width, from) = start.get();
                let width = (width + (at - from) as i32).clamp(MIN_WIDTH, MAX_WIDTH);
                column.set_width_request(width);
                widths.borrow_mut().insert(dir(), width);
            }
        }
    });
    drag.connect_drag_end(move |_, _, _| {
        let width = column.upgrade().map_or(0, |c| c.width_request());
        if width > 0 && width != start.get().0 {
            send(AppMsg::View(ViewMsg::ColumnResized(width)));
        }
    });
    edge.add_controller(drag);
    edge
}
