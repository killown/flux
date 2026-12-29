use super::procfs::{
    count_fds, format_bytes, format_duration, get_cmdline, get_cwd, get_io_stats, parse_stat,
    parse_statm, state_name,
};
use crate::domain::model::{AppMsg, CommandMsg, TasksMsg};
use crate::infra::tasks::TaskQueue;
use adw::prelude::*;
use gtk::glib;
use gtk::pango;
use relm4::prelude::*;
use std::sync::Arc;
use std::time::Instant;

fn copy_to_clipboard(text: &str) {
    if let Some(display) = adw::gdk::Display::default() {
        display.clipboard().set_text(text);
    }
}

// ─── Handle ──────────────────────────────────────────────────────────────────

#[derive(Debug)]
pub struct CommandDialogHandle {
    #[allow(dead_code)]
    window: adw::Dialog,
    text_view: gtk::TextView,
    pub task_id: u64,
    #[allow(dead_code)]
    action_name: Option<String>,
    no_dialog_switch: gtk::Switch,
    #[allow(dead_code)]
    sender: relm4::Sender<AppMsg>,
}

impl CommandDialogHandle {
    pub fn append_output(&self, line: &str) {
        let buffer = self.text_view.buffer();
        let mut end_iter = buffer.end_iter();
        buffer.insert(&mut end_iter, &format!("{}\n", line));
    }

    #[allow(dead_code)]
    pub fn close(&mut self) {
        self.window.close();
    }

    pub fn update_switch_state(&self, active: bool) {
        self.no_dialog_switch.set_active(active);
    }
}

// ─── Factory ──────────────────────────────────────────────────────────────────

pub fn create_command_dialog(
    task_id: u64,
    queue: Arc<TaskQueue>,
    sender: relm4::Sender<AppMsg>,
) -> CommandDialogHandle {
    crate::hit!("create_command_dialog");
    let window = gtk::Application::default().active_window();

    let dialog = adw::Dialog::builder()
        .title(crate::i18n::tr("Command Output"))
        .content_width(600)
        .content_height(440)
        .build();

    let task = queue
        .snapshot()
        .iter()
        .find(|(id, _)| *id == task_id)
        .map(|(_, task)| task.clone());
    let action_name = task.as_ref().and_then(|task| task.action_name.clone());

    let title = gtk::Label::new(Some(&crate::i18n::tr("Command Output")));
    title.add_css_class("heading");
    let cancel_btn = gtk::Button::builder()
        .label(crate::i18n::tr("Cancel"))
        .css_classes(["destructive-action"])
        .build();
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .title_widget(&title)
        .css_classes(["flux-command-header"])
        .build();
    header.pack_end(&cancel_btn);

    // ─── Command and folder ─────────────────────────────────────────────────

    let label = |css: &[&str]| {
        gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .css_classes(css.to_vec())
            .build()
    };
    let cmd_label = label(&["monospace"]);
    cmd_label.set_selectable(true);
    cmd_label.set_wrap(true);
    cmd_label.set_wrap_mode(pango::WrapMode::WordChar);
    cmd_label.set_lines(3);
    cmd_label.set_ellipsize(pango::EllipsizeMode::End);
    let cwd_label = label(&["caption", "dim-label"]);
    cwd_label.set_ellipsize(pango::EllipsizeMode::Middle);
    let command = task.as_ref().map(|task| {
        let command = task.full_command.as_ref().unwrap_or(&task.label);
        command.clone()
    });
    let command = command.unwrap_or_default();
    cmd_label.set_text(&command);
    cmd_label.set_tooltip_text(Some(&command));

    let copy_command = gtk::Button::builder()
        .icon_name("flux-edit-copy-symbolic")
        .tooltip_text(crate::i18n::tr("Copy command"))
        .css_classes(["flat", "circular"])
        .valign(gtk::Align::Center)
        .build();
    copy_command.connect_clicked(move |_| copy_to_clipboard(&command));

    let cmd_text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    cmd_text.append(&cmd_label);
    let status = gtk::Label::new(None);
    status.set_css_classes(&["caption", "dim-label", "numeric"]);
    let status_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    status_row.append(&cwd_label);
    status_row.append(&status);
    cmd_text.append(&status_row);
    let cmd_row = gtk::Box::builder()
        .spacing(8)
        .css_classes(["flux-command-block"])
        .build();
    cmd_row.append(&cmd_text);
    cmd_row.append(&copy_command);

    // ─── Output ─────────────────────────────────────────────────────────────

    let text_view = gtk::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::WordChar)
        .top_margin(10)
        .bottom_margin(10)
        .left_margin(12)
        .right_margin(12)
        .css_classes(["flux-command-text"])
        .build();
    let empty = gtk::Label::builder()
        .label(crate::i18n::tr("No output yet"))
        .css_classes(["dim-label"])
        .can_target(false)
        .build();
    let has_text = empty.clone();
    text_view
        .buffer()
        .connect_changed(move |buffer| has_text.set_visible(buffer.char_count() == 0));
    if let Some(task) = &task {
        let lines = task.output.iter().map(|line| format!("{line}\n"));
        text_view.buffer().set_text(&lines.collect::<String>());
    }
    let scrolled = gtk::ScrolledWindow::builder().child(&text_view).build();
    // Follows new lines, unless the user scrolled up.
    let at_end = std::rc::Rc::new(std::cell::Cell::new(true));
    let follow = at_end.clone();
    let end = |adj: &gtk::Adjustment| adj.upper() - adj.page_size();
    let adjustment = scrolled.vadjustment();
    adjustment.connect_value_changed(move |adj| at_end.set(adj.value() >= end(adj) - 20.0));
    adjustment.connect_changed(move |adj| {
        if follow.get() {
            let adj = adj.clone();
            glib::idle_add_local_once(move || adj.set_value(end(&adj)));
        }
    });
    let output = gtk::Overlay::builder()
        .vexpand(true)
        .overflow(gtk::Overflow::Hidden)
        .css_classes(["flux-command-block", "flux-command-output"])
        .child(&scrolled)
        .build();
    output.add_overlay(&empty);

    // ─── Details ────────────────────────────────────────────────────────────

    let grid = gtk::Grid::builder()
        .column_spacing(16)
        .row_spacing(4)
        .hexpand(true)
        .build();
    let mut rows = 0;
    let mut detail = |name: String| {
        let name = gtk::Label::builder()
            .label(name.trim_end_matches([':', '：']))
            .xalign(0.0)
            .valign(gtk::Align::Start)
            .css_classes(["caption", "dim-label"])
            .build();
        let value = label(&["caption"]);
        value.set_selectable(true);
        value.set_wrap(true);
        grid.attach(&name, 0, rows, 1, 1);
        grid.attach(&value, 1, rows, 1, 1);
        rows += 1;
        value
    };
    let pid_label = detail(crate::i18n::tr("PID:"));
    let state_label = detail(crate::i18n::tr("State:"));
    let cpu_label = detail(crate::i18n::tr("CPU time:"));
    let mem_label = detail(crate::i18n::tr("Memory (RSS/VMS):"));
    let threads_label = detail(crate::i18n::tr("Threads:"));
    let fds_label = detail(crate::i18n::tr("Open FDs:"));

    let copy_button = gtk::Button::builder()
        .icon_name("flux-edit-copy-symbolic")
        .tooltip_text(crate::i18n::tr("Copy all info to clipboard"))
        .css_classes(["flat", "circular"])
        .valign(gtk::Align::Start)
        .build();
    let details = gtk::Box::builder()
        .css_classes(["flux-command-block"])
        .build();
    details.append(&grid);
    details.append(&copy_button);
    let revealer = gtk::Revealer::builder()
        .child(&details)
        .visible(false)
        .build();

    let chevron = gtk::Image::from_icon_name("flux-pan-end-symbolic");
    let details_content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    details_content.append(&chevron);
    details_content.append(&gtk::Label::new(Some(&crate::i18n::tr("Details"))));
    let details_button = gtk::ToggleButton::builder()
        .child(&details_content)
        .css_classes(["flat"])
        .build();
    let details_revealer = revealer.clone();
    details_button.connect_toggled(move |button| {
        let open = button.is_active();
        chevron.set_icon_name(Some(if open {
            "flux-pan-down-symbolic"
        } else {
            "flux-pan-end-symbolic"
        }));
        details_revealer.set_visible(open);
        details_revealer.set_reveal_child(open);
    });

    // ─── Footer ─────────────────────────────────────────────────────────────

    let no_dialog_switch = gtk::Switch::builder().valign(gtk::Align::Center).build();
    let switch_box = gtk::Box::builder()
        .spacing(8)
        .halign(gtk::Align::End)
        .hexpand(true)
        .visible(action_name.is_some())
        .tooltip_text(crate::i18n::tr("When enabled, this command will not show the output dialog again. This setting is saved in your menu configuration."))
        .build();
    let switch_label = gtk::Label::new(Some(&crate::i18n::tr("Don't show again")));
    switch_label.add_css_class("dim-label");
    switch_box.append(&switch_label);
    switch_box.append(&no_dialog_switch);
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.append(&details_button);
    footer.append(&switch_box);

    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .margin_top(6)
        .margin_bottom(12)
        .margin_start(14)
        .margin_end(14)
        .build();
    body.append(&cmd_row);
    body.append(&output);
    body.append(&revealer);
    body.append(&footer);
    let content_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content_box.append(&header);
    content_box.append(&body);
    dialog.set_child(Some(&content_box));

    let mut previous: Option<(f64, Instant)> = None;

    // ─── Signals ────────────────────────────────────────────────────────────

    let s_cancel = sender.clone();
    let dialog_cancel = dialog.clone();
    cancel_btn.connect_clicked(move |_| {
        let _ = s_cancel.send(AppMsg::Tasks(TasksMsg::CancelTask(task_id)));
        dialog_cancel.close();
    });

    // Switch: toggle flag and close dialog if suppressing
    let sender_switch = sender.clone();
    let action_name_switch = action_name.clone();
    let dialog_switch = dialog.clone();
    let suppressed = std::rc::Rc::new(std::cell::Cell::new(false));
    let suppressed_closed = suppressed.clone();
    no_dialog_switch.connect_state_set(move |_switch, state| {
        if let Some(ref name) = action_name_switch {
            let _ = sender_switch.send(AppMsg::Command(CommandMsg::ToggleNoCommandDialog(
                name.clone(),
            )));
            if state {
                // Dismiss the dialog without cancelling the task, so it keeps running
                let _ = sender_switch.send(AppMsg::Command(CommandMsg::CommandDialogClosed));
                suppressed.set(true);
                dialog_switch.force_close();
            }
        }
        glib::Propagation::Proceed
    });

    let queue_for_copy = queue.clone();
    let task_id_copy = task_id;
    copy_button.connect_clicked(move |_| {
        if let Some((_, task)) = queue_for_copy
            .snapshot()
            .iter()
            .find(|(id, _)| *id == task_id_copy)
        {
            let pid = task.pid.unwrap_or(0);
            let cmd = get_cmdline(pid)
                .or_else(|| task.full_command.clone())
                .unwrap_or_else(|| task.label.clone());
            let io = get_io_stats(pid)
                .unwrap_or_else(|| crate::i18n::tr("I/O: (unavailable)").to_string());
            let cwd = get_cwd(pid).unwrap_or_else(|| crate::i18n::tr("N/A").to_string());

            let (state_str, cpu, mem, threads) = if let Some(s) = parse_stat(pid) {
                (
                    state_name(s.state),
                    format_duration(s.utime + s.stime),
                    format_bytes(s.rss),
                    s.num_threads.to_string(),
                )
            } else {
                (
                    crate::i18n::tr("Unknown"),
                    crate::i18n::tr("N/A"),
                    crate::i18n::tr("N/A"),
                    crate::i18n::tr("N/A"),
                )
            };
            let fds = count_fds(pid)
                .map_or_else(|| crate::i18n::tr("N/A").to_string(), |n| n.to_string());

            let full = format!(
                "{} {}\n{} {}\n{} {}\n{} {}\n{} {}\n{} {}\n{} {}\n{} {}\n{} {}",
                crate::i18n::tr("PID:"),
                pid,
                crate::i18n::tr("State:"),
                state_str,
                crate::i18n::tr("CPU time:"),
                cpu,
                crate::i18n::tr("Memory (RSS):"),
                mem,
                crate::i18n::tr("Threads:"),
                threads,
                crate::i18n::tr("Open FDs:"),
                fds,
                crate::i18n::tr("CWD:"),
                cwd,
                crate::i18n::tr("I/O:"),
                io,
                crate::i18n::tr("Command:"),
                cmd
            );
            copy_to_clipboard(&full);
        }
    });

    let queue_clone = queue.clone();
    let task_id_clone = task_id;
    let dialog_weak = dialog.downgrade();

    let sender_timer = sender.clone();

    let mut refresh = move || {
        let Some(win) = dialog_weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let snapshot = queue_clone.snapshot();
        let Some((_, task)) = snapshot.iter().find(|(id, _)| *id == task_id_clone) else {
            let _ = sender_timer.send(AppMsg::Command(CommandMsg::CommandDialogClosed));
            win.close();
            return glib::ControlFlow::Break;
        };
        let elapsed = format_duration(task.started_at.elapsed().as_secs_f64());
        status.set_text(&format!("{} · {elapsed}", crate::i18n::tr("Running")));

        let pid = task.pid.unwrap_or(0);
        if pid == 0 {
            return glib::ControlFlow::Continue;
        }
        let unknown = || crate::i18n::tr("N/A");
        cwd_label.set_text(&get_cwd(pid).unwrap_or_default());
        pid_label.set_text(&pid.to_string());
        if let Some(s) = parse_stat(pid) {
            let cpu_total = s.utime + s.stime;
            let cpu_pct = previous.map_or(0.0, |(cpu, at)| {
                (cpu_total - cpu).max(0.0) / at.elapsed().as_secs_f64().max(0.1) * 100.0
            });
            previous = Some((cpu_total, Instant::now()));
            state_label.set_text(&state_name(s.state));
            cpu_label.set_text(&format!("{} ({cpu_pct:.0}%)", format_duration(cpu_total)));
            mem_label.set_text(&format!(
                "{} / {}",
                format_bytes(s.rss),
                format_bytes(parse_statm(pid).unwrap_or(0))
            ));
            threads_label.set_text(&s.num_threads.to_string());
        } else {
            state_label.set_text(&unknown());
        }
        fds_label.set_text(&count_fds(pid).map_or_else(unknown, |n| n.to_string()));
        glib::ControlFlow::Continue
    };
    refresh();
    glib::timeout_add_local(std::time::Duration::from_secs(1), refresh);

    let s_close = sender.clone();
    dialog.connect_closed(move |_| {
        if suppressed_closed.get() {
            return;
        }
        let _ = s_close.send(AppMsg::Command(CommandMsg::CommandDialogClosed));
        let _ = s_close.send(AppMsg::Tasks(TasksMsg::CancelTask(task_id)));
    });

    dialog.present(window.as_ref());

    CommandDialogHandle {
        window: dialog,
        text_view,
        task_id,
        action_name,
        no_dialog_switch,
        sender,
    }
}
