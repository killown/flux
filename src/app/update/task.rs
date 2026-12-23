use crate::app::state::FluxApp;
use crate::domain::model::{AppMsg, CancelHandle, ViewMsg};
use libc;
use relm4::prelude::*;

impl FluxApp {
    pub fn handle_task_progress(
        &mut self,
        id: u64,
        label: String,
        current: u64,
        total: u64,
        total_items: usize,
        cancellable: CancelHandle,
    ) {
        crate::hit!("handle_task_progress");
        self.task_queue
            .update(id, label, current, total, total_items, cancellable);

        if let Some(dialog) = &mut self.transfer_dialog {
            dialog.refresh();
        }
    }

    pub fn handle_cancel_task(&mut self, id: u64, sender: &AsyncComponentSender<Self>) {
        crate::hit!("handle_cancel_task");
        let pid = self
            .task_queue
            .snapshot()
            .iter()
            .find(|(tid, _)| *tid == id)
            .and_then(|(_, task)| task.pid)
            .filter(|&p| p != 0);

        self.task_queue.cancel(id);

        if let Some(pid) = pid {
            eprintln!("[cancel] pgid={} kill={}", pid, unsafe {
                libc::kill(-(pid as i32), libc::SIGKILL)
            });
        } else {
            eprintln!("[cancel] pid=None");
        }

        sender.input(AppMsg::View(ViewMsg::SelectionChanged { tab_id: None }));
    }

    pub fn handle_task_completed(&mut self, id: u64) {
        crate::hit!("handle_task_completed");
        self.task_queue.remove(id);

        if let Some(dialog) = &mut self.transfer_dialog {
            dialog.refresh();
        }
    }

    pub fn handle_cancel_all_tasks(&mut self, sender: &AsyncComponentSender<Self>) {
        crate::hit!("handle_cancel_all_tasks");
        for (_, task) in self.task_queue.snapshot() {
            if let Some(pid) = task.pid.filter(|&p| p != 0) {
                unsafe {
                    libc::kill(-(pid as i32), libc::SIGKILL);
                }
            }
        }
        self.task_queue.cancel_all();
        sender.input(AppMsg::View(ViewMsg::SelectionChanged { tab_id: None }));
    }

    pub fn handle_task_queue_tick(&mut self, sender: &AsyncComponentSender<Self>) {
        crate::hit!("handle_task_queue_tick");
        match self.task_queue.summary() {
            Some((1, 1, pct)) => {
                self.selection_status = format!("[Copying 1 file | {:.0}%]", pct * 100.0);
            }
            Some((1, items, pct)) => {
                self.selection_status = format!("[Copying {} files | {:.0}%]", items, pct * 100.0);
            }
            Some((n, items, pct)) => {
                self.selection_status =
                    format!("[{} operations, {} files | {:.0}%]", n, items, pct * 100.0);
            }
            None => {
                if self.selection_status.starts_with('[') {
                    self.selection_status = String::new();
                    sender.input(AppMsg::View(ViewMsg::SelectionChanged { tab_id: None }));
                }
            }
        }
    }

    pub fn handle_show_transfer_dialog(&mut self) {
        crate::hit!("handle_show_transfer_dialog");
        if self.transfer_dialog.is_some() {
            return;
        }
        // Don't open while a conflict-resolution dialog is blocking a worker.
        if self.conflict_dialog_active {
            return;
        }
        if self.command_dialog.is_some() {
            return;
        }
        if self.task_queue.is_empty() {
            return;
        }

        let dialog = crate::ui::dialog::transfer::create_transfer_dialog(
            self.task_queue.clone(),
            crate::infra::SENDER
                .get()
                .expect("SENDER not initialised")
                .clone(),
        );
        self.transfer_dialog = Some(dialog);
    }

    pub fn handle_show_transfer_dialog_if_active(&mut self, id: u64) {
        crate::hit!("handle_show_transfer_dialog_if_active");
        if self.transfer_dialog.is_some() {
            return;
        }
        // Don't open while a conflict-resolution dialog is blocking a worker.
        if self.conflict_dialog_active {
            return;
        }
        let still_active = self
            .task_queue
            .snapshot()
            .iter()
            .any(|(task_id, _)| *task_id == id);

        if still_active {
            self.handle_show_transfer_dialog();
        }
    }

    pub fn handle_show_command_dialog(&mut self, id: u64) {
        crate::hit!("handle_show_command_dialog");
        if self.command_dialog.is_some() {
            return;
        }

        let dialog = crate::ui::dialog::command::create_command_dialog(
            id,
            self.task_queue.clone(),
            crate::infra::SENDER
                .get()
                .expect("SENDER not initialised")
                .clone(),
        );
        self.command_dialog = Some(dialog);
    }

    pub fn handle_show_command_dialog_if_active(&mut self, id: u64) {
        crate::hit!("handle_show_command_dialog_if_active");
        if self.command_dialog.is_some() {
            return;
        }

        let still_active = self
            .task_queue
            .snapshot()
            .iter()
            .any(|(task_id, _)| *task_id == id);

        if still_active {
            self.handle_show_command_dialog(id);
        }
    }

    pub fn handle_command_dialog_closed(&mut self) {
        self.command_dialog = None;
    }

    pub fn handle_transfer_dialog_closed(&mut self) {
        crate::hit!("handle_transfer_dialog_closed");
        if let Some(mut dialog) = self.transfer_dialog.take() {
            dialog.close();
        }
    }

    pub fn handle_refresh_path(&mut self, sender: &AsyncComponentSender<Self>) {
        crate::hit!("handle_refresh_path");
        if self.search.content_searching {
            return;
        }

        let p = self.current_path.clone();
        let path_str = p.to_string_lossy();

        if path_str.starts_with("tags://")
            || self.filter.starts_with('#')
            || self.filter.starts_with(":tag:")
            || self.filter.starts_with(":t:")
        {
            return;
        }

        self.is_loading = true;
        // Losing the selection would close the columns to its right.
        if self.columns_shown() && self.pending_pick.is_none() {
            self.pending_pick = self
                .get_selected_path()
                .map(|path| crate::app::state::PendingPick::new(Some(path), false));
        }

        if crate::infra::network::is_network_uri(&p) {
            self.load_network(&path_str, None, sender.clone());
        } else {
            self.load_path(p, sender);
        }
    }

    pub fn show_transfer_button(&self) -> bool {
        self.task_queue.summary().is_some() && self.transfer_dialog.is_none()
    }
}
