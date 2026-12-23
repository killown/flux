use super::shortcuts::setup_shortcuts;
use super::watcher::setup_config_watcher;
use crate::app::state::FluxApp;
use crate::domain::model::{AppInit, AppMsg, NavigationMsg, WindowOptions};
use adw::prelude::*;
use adw::{gio, glib};
use relm4::prelude::*;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

pub(super) fn launch_main_app(
    start_path: PathBuf,
    open_archive: Option<PathBuf>,
    quick_list: Option<Vec<PathBuf>>,
    tag_search: Option<String>,
    opts: WindowOptions,
    cwd_rx: Option<Receiver<PathBuf>>,
) {
    std::thread::spawn(|| {
        let _ = crate::infra::git::is_nerd_font_available();
    });

    std::thread::spawn(|| {
        let _monitor = {
            crate::hit!("warm_volume_monitor");
            gio::VolumeMonitor::get()
        };
        loop {
            std::thread::park();
        }
    });

    // Defer non-critical CSS/Theme loading and dependency checks by 150ms.
    glib::timeout_add_local(std::time::Duration::from_millis(150), move || {
        crate::hit!("launch_main_app:deferred_init");
        crate::utils::helpers::load_custom_css();
        crate::utils::helpers::load_custom_background_images();
        setup_config_watcher();
        crate::infra::terminal::setup_goto_watcher();
        crate::infra::terminal::setup_selection_server();
        crate::infra::window_control::setup_toggle_server();
        std::thread::spawn(crate::utils::deps::check_optional_deps);
        glib::ControlFlow::Break
    });

    // Keeps preview colors in sync with the libadwaita light/dark scheme.
    // Deferred: StyleManager::default() can block on org.freedesktop.portal.Settings
    // activation, which is 250-900 ms on a cold session-bus portal.
    glib::idle_add_local_once(|| {
        crate::hit!("launch_main_app:style_manager");
        let style_manager = adw::StyleManager::default();
        crate::ui::panels::preview::syntax::set_dark(style_manager.is_dark());
        style_manager.connect_dark_notify(|sm| {
            crate::ui::panels::preview::syntax::set_dark(sm.is_dark());
        });
    });

    // --- MAIN APP HANDLER ---
    // NOTE:
    // Setting application_id with .flags(gio::ApplicationFlags...) in the
    // builder triggers a synchronous D-Bus handshake and Wayland compositor
    // lookup that blocks the main thread for around ~200ms.
    let base_app = {
        crate::hit!("launch_main_app:build_application");
        adw::Application::builder().build()
    };

    assert!(
        base_app.application_id().is_none(),
        "\n\n[flux] STARTUP REGRESSION: application_id is set on the main adw::Application.\n\
     This triggers a synchronous D-Bus name acquisition and Wayland compositor\n\
     lookup on the main thread, adding ~200ms to startup time.\n\
     Remove .application_id(...) from the adw::Application::builder() call.\n"
    );

    assert!(
        !base_app.flags().contains(gio::ApplicationFlags::NON_UNIQUE),
        "\n\n[flux] STARTUP REGRESSION: NON_UNIQUE flag is set on the main adw::Application.\n\
     This triggers a synchronous D-Bus handshake and Wayland compositor lookup\n\
     on the main thread, adding ~200ms to startup time.\n\
     Remove .flags(gio::ApplicationFlags::NON_UNIQUE) from the adw::Application::builder() call.\n"
    );

    // relm4 shows the window while `init` is still awaiting, so applying the
    // size and maximize state inside `init` races with the first frame. Doing
    // it when the window joins the application sends the maximize request
    // before the window is first shown.
    // Only the first window is the main one, later dialogs must not maximize.
    let geometry_applied = std::cell::Cell::new(false);
    base_app.connect_window_added(move |_, window| {
        if geometry_applied.replace(true) {
            return;
        }
        crate::hit!("launch_main_app:window_added");
        let ui = crate::utils::load_config().ui;
        window.set_default_size(ui.startup_window_width, ui.startup_window_height);
        if ui.start_maximized {
            window.maximize();
        }
    });

    {
        crate::hit!("launch_main_app:setup_shortcuts");
        setup_shortcuts(&base_app);
    }

    // Widgets look their icons up while they are built, so this can't wait for the window.
    base_app.connect_startup(|_| crate::utils::helpers::register_resources());

    // Global menu: `set_menubar` needs a registered application,
    // so the menubar is installed from `startup`.
    {
        crate::hit!("launch_main_app:menubar");
        base_app.connect_startup(crate::app::menubar::install);
    }

    let app: RelmApp<AppMsg> = RelmApp::from_app(base_app);
    app.allow_multiple_instances(true);

    // Drain the `--cwd` IPC channel on the GTK thread.
    if let Some(rx) = cwd_rx {
        forward_ipc_to_app(rx);
    }

    app.with_args(vec![]).run_async::<FluxApp>(AppInit {
        start_path,
        open_archive,
        quick_list,
        tag_search,
        opts,
    });
}

/// Drains IPC navigation requests into the app message loop on the GTK thread.
fn forward_ipc_to_app(rx: Receiver<PathBuf>) {
    crate::hit!("forward_ipc_to_app");
    glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
        while let Ok(path) = rx.try_recv() {
            if let Some(sender) = crate::infra::SENDER.get() {
                let _ = sender.send(AppMsg::Navigation(NavigationMsg::Navigate(path)));
            }
        }
        glib::ControlFlow::Continue
    });
}
