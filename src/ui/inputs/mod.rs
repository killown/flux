mod capture;
mod click_toggle;
mod deselect;
mod middle_click;
mod mouse;
mod navigation;
mod shortcuts;
mod util;

pub(crate) use util::find_flux_path_ancestor;

use crate::app::state::FluxApp;
use crate::ui::keymap::KeyMap;
use gtk::prelude::*;
use relm4::prelude::*;

/// Attaches all input controllers to the window/view.
///
/// `terminal_area` is the [`gtk::DrawingArea`] that backs the embedded terminal.
/// When it holds keyboard focus, `Tab` is yielded to it (shell completion) instead
/// of being consumed by the file-grid cycle shortcut.
pub fn setup_controllers(
    window: &impl IsA<gtk::Widget>,
    tab_view: &adw::TabView,
    sender: relm4::AsyncComponentSender<FluxApp>,
    header_stack: &gtk::Stack,
    keymap: &KeyMap,
    terminal_area: &gtk::DrawingArea,
) {
    crate::hit!("setup_controllers");

    navigation::setup_navigation(window, header_stack, terminal_area, sender.clone());
    click_toggle::setup_click_toggle(window, tab_view);
    middle_click::setup_middle_click(window, sender.clone());
    capture::setup_capture(window, sender.clone(), keymap);
    navigation::setup_history(window, sender.clone(), keymap);
    shortcuts::setup_global_shortcuts(window, sender.clone(), keymap);
    mouse::setup_swipe(window, sender.clone());
    mouse::setup_mouse_back_forward(window, sender.clone());
    shortcuts::setup_settings_shortcut(window, keymap);

    crate::ui::menu::secondary::setup_secondary_menu_gesture(window, sender);
}

pub fn setup_tab_grid_controllers(
    grid_view: &gtk::GridView,
    sender: &relm4::AsyncComponentSender<FluxApp>,
) {
    crate::hit!("setup_tab_grid_controllers");
    deselect::setup_deselect_on_background_click(grid_view, sender.clone());
}
