//! Leaf widgets of the main header bar.

use crate::app::state::FluxApp;
use crate::domain::model::{
    AppMsg, ArchiveMsg, FileOpsMsg, NavigationMsg, PreviewMsg, SearchMsg, TabsMsg, ViewMode,
    ViewMsg,
};
use crate::i18n::tr;
use crate::ui::constants;
use adw::prelude::*;
use relm4::prelude::*;

fn pointer_cursor(widget: &impl IsA<gtk::Widget>) {
    widget.connect_realize(|w| FluxApp::set_cursor_pointer(w.upcast_ref(), true));
}

pub(in crate::ui::view) fn icon_row(icon_name: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, constants::HEADER_BTN_SPACING);
    row.append(&gtk::Image::from_icon_name(icon_name));
    row
}

fn icon_label_row(icon_name: &str, label: &str) -> gtk::Box {
    let row = icon_row(icon_name);
    row.append(&gtk::Label::new(Some(label)));
    row
}

pub(in crate::ui::view) fn build_sort_indicator(
    sender: &AsyncComponentSender<FluxApp>,
) -> gtk::Box {
    let container = gtk::Box::new(gtk::Orientation::Horizontal, constants::STATUS_ICON_SPACING);
    container.set_margin_end(constants::HEADER_MARGIN_END);
    container.set_valign(gtk::Align::Center);
    container.add_css_class(constants::SORT_CONTAINER_CLASS);

    let click = gtk::GestureClick::new();
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let s = sender.clone();
    click.connect_pressed(move |gesture, _, _, _| {
        gesture.set_state(gtk::EventSequenceState::Claimed);
        s.input(AppMsg::View(ViewMsg::CycleSort));
    });
    container.add_controller(click);
    container
}

pub(in crate::ui::view) fn build_main_menu_button() -> gtk::MenuButton {
    let button = gtk::MenuButton::new();
    button.set_icon_name("flux-open-menu-symbolic");
    button.set_tooltip_text(Some(&crate::i18n::markup_tr("Main Menu")));
    button.add_css_class("flat");
    pointer_cursor(&button);
    button
}

pub(in crate::ui::view) fn build_git_menu_button() -> gtk::MenuButton {
    let button = gtk::MenuButton::new();
    button.set_icon_name("flux-git-symbolic");
    button.set_tooltip_text(Some(&crate::i18n::markup_tr("Git Actions")));
    button.add_css_class("flat");
    pointer_cursor(&button);
    button
}

pub(in crate::ui::view) fn build_empty_trash_button(
    sender: &AsyncComponentSender<FluxApp>,
) -> gtk::Button {
    let button = gtk::Button::new();
    button.set_tooltip_text(Some(&crate::i18n::markup_tr("Empty Trash")));
    button.add_css_class(constants::DESTRUCTIVE_ACTION_CLASS);
    pointer_cursor(&button);
    let s = sender.clone();
    button.connect_clicked(move |_| s.input(AppMsg::FileOps(FileOpsMsg::EmptyTrash)));
    button.set_child(Some(&icon_label_row(
        constants::ICON_TRASH,
        &tr("Empty Trash"),
    )));
    button
}

pub(in crate::ui::view) fn build_extract_archive_button(
    sender: &AsyncComponentSender<FluxApp>,
) -> gtk::Button {
    let button = gtk::Button::new();
    button.set_tooltip_text(Some(&crate::i18n::markup_tr("Extract Archive")));
    button.add_css_class("suggested-action");
    pointer_cursor(&button);
    let s = sender.clone();
    button.connect_clicked(move |_| s.input(AppMsg::Archive(ArchiveMsg::ExtractArchive)));
    button.set_child(Some(&icon_label_row(
        "flux-archive-extract-symbolic",
        &tr("Extract"),
    )));
    button
}

pub(in crate::ui::view) fn build_recents_button(
    sender: &AsyncComponentSender<FluxApp>,
) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class(constants::DESTRUCTIVE_ACTION_CLASS);
    pointer_cursor(&button);
    let s = sender.clone();
    button.connect_clicked(move |_| s.input(AppMsg::Navigation(NavigationMsg::ClearRecents)));
    button
}

/// One of the grid, list and columns buttons.
pub(in crate::ui::view) fn build_view_button(
    sender: &AsyncComponentSender<FluxApp>,
    mode: ViewMode,
) -> gtk::ToggleButton {
    let (icon, tooltip) = match mode {
        ViewMode::Grid => ("flux-view-grid-symbolic", "Grid View"),
        ViewMode::List => ("flux-view-list-symbolic", "List View"),
        ViewMode::Columns => ("flux-view-dual-symbolic", "Column View"),
    };
    let button = gtk::ToggleButton::new();
    button.set_icon_name(icon);
    button.set_tooltip_text(Some(&crate::i18n::markup_tr(tooltip)));
    pointer_cursor(&button);
    let s = sender.clone();
    button.connect_clicked(move |_| s.input(AppMsg::View(ViewMsg::SetViewMode(mode))));
    button
}

/// Holds the view buttons but asks for the width of one, so they never count
/// in the smallest window size.
pub(in crate::ui::view) fn build_view_slot() -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::External)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_width(true)
        .propagate_natural_height(true)
        .build()
}

/// Extra width the path gets before the view buttons do.
const PATH_ROOM: i32 = 200;

/// Shows `button` instead of the view buttons in `slot` when they do not fit,
/// and the sort icon without its name.
pub(in crate::ui::view) fn fit_view_switch(
    header: &adw::HeaderBar,
    slot: &gtk::ScrolledWindow,
    button: &gtk::ToggleButton,
    sort_label: &gtk::Label,
) {
    let (slot, button, sort_label) = (slot.clone(), button.clone(), sort_label.clone());
    let attach = move |header: &adw::HeaderBar| {
        let Some(clock) = header.frame_clock() else {
            return;
        };
        let header = header.downgrade();
        let (slot, button, sort_label) = (slot.clone(), button.clone(), sort_label.clone());
        clock.connect_layout(move |_| {
            let Some(header) = header.upgrade().filter(|header| header.width() > 0) else {
                return;
            };
            let Some(switch) = slot.child() else { return };
            let measure = |w: &gtk::Widget| w.measure(gtk::Orientation::Horizontal, -1);
            let current: &gtk::Widget = if slot.get_visible() {
                slot.upcast_ref()
            } else {
                button.upcast_ref()
            };
            // Room left once everything else has its smallest size.
            let room = header.width() - measure(header.upcast_ref()).0 + measure(current).0;
            let fits = room >= measure(&switch).1 + PATH_ROOM;
            if fits == slot.get_visible() {
                return;
            }
            // Not during the layout itself.
            let (slot, button, sort_label) = (slot.clone(), button.clone(), sort_label.clone());
            gtk::glib::idle_add_local_once(move || {
                slot.set_visible(fits);
                button.set_visible(!fits);
                sort_label.set_visible(fits);
            });
        });
    };
    if header.is_realized() {
        attach(header);
    }
    header.connect_realize(attach);
}

pub(in crate::ui::view) fn build_list_toggle(
    sender: &AsyncComponentSender<FluxApp>,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_tooltip_text(Some(&crate::i18n::markup_tr("Switch View")));
    button.add_css_class("flat");
    pointer_cursor(&button);
    let s = sender.clone();
    button.connect_clicked(move |_| s.input(AppMsg::View(ViewMsg::ToggleListMode)));
    button
}

pub(in crate::ui::view) fn build_filter_toggle(
    sender: &AsyncComponentSender<FluxApp>,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_tooltip_text(Some(&crate::i18n::markup_tr("Filter by Pattern")));
    button.add_css_class("flat");
    pointer_cursor(&button);
    button.set_icon_name("flux-view-filter-symbolic");
    let s = sender.clone();
    button.connect_clicked(move |_| s.input(AppMsg::Search(SearchMsg::ToggleFilterBar)));
    button
}

pub(in crate::ui::view) fn build_split_toggle(
    sender: &AsyncComponentSender<FluxApp>,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_icon_name("flux-view-split-symbolic");
    button.set_tooltip_text(Some(&crate::i18n::markup_tr("Split Tab")));
    button.add_css_class("flat");
    pointer_cursor(&button);
    let s = sender.clone();
    button.connect_clicked(move |_| s.input(AppMsg::Tabs(TabsMsg::ToggleSplit)));
    button
}

pub(in crate::ui::view) fn build_preview_toggle(
    sender: &AsyncComponentSender<FluxApp>,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_icon_name("flux-view-reveal-symbolic");
    button.set_tooltip_text(Some(&crate::i18n::markup_tr("Toggle Preview Panel")));
    button.add_css_class("flat");
    pointer_cursor(&button);
    let s = sender.clone();
    button.connect_clicked(move |_| s.input(AppMsg::Preview(PreviewMsg::TogglePreview)));
    button
}
