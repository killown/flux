//! Renames all selected files together, with a preview of every new name.

use super::rename_ai::AiTab;
use crate::domain::model::bulk_rename::{plan_names, NameProblem, RenamePlan, DATE_FORMATS};
use crate::domain::model::{AiConfig, RenameItem, RenameRule};
use crate::i18n::{markup_tr, ntr, tr};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;

struct Form {
    stack: adw::ViewStack,
    find: adw::EntryRow,
    with: adw::EntryRow,
    match_case: adw::SwitchRow,
    regex: adw::SwitchRow,
    template: adw::EntryRow,
    start: adw::SpinRow,
    digits: adw::SpinRow,
    date: adw::ComboRow,
    ai: Option<Rc<AiTab>>,
}

struct Preview {
    items: Vec<RenameItem>,
    taken: HashMap<PathBuf, HashSet<OsString>>,
    plans: RefCell<Vec<RenamePlan>>,
    rows: gio::ListStore,
    status: gtk::Label,
    rename: gtk::Button,
    /// The names can be typed over.
    editable: Rc<Cell<bool>>,
}

pub fn show_bulk_rename_dialog(
    parent: Option<&gtk::Window>,
    items: Vec<RenameItem>,
    ai: AiConfig,
    on_rename: impl Fn(Vec<(PathBuf, PathBuf)>) + 'static,
) {
    crate::hit!("show_bulk_rename_dialog");
    // The tab stays away until there is a service to ask.
    let ai = (!ai.services.is_empty()).then(|| AiTab::build(ai, &items));
    let form = Rc::new(Form::build(ai));
    let editable = Rc::new(Cell::new(false));
    let edited: OnEdit = Rc::default();
    let rows = gio::ListStore::new::<glib::BoxedAnyObject>();

    let cancel = gtk::Button::with_label(&tr("Cancel"));
    let rename = gtk::Button::with_label(&tr("Rename"));
    rename.add_css_class("suggested-action");
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .css_classes(["flux-rename-header"])
        .title_widget(
            &adw::ViewSwitcher::builder()
                .stack(&form.stack)
                .policy(adw::ViewSwitcherPolicy::Wide)
                .build(),
        )
        .build();
    header.pack_start(&cancel);
    header.pack_end(&rename);

    let status = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["dim-label"])
        .build();
    let list = gtk::ScrolledWindow::builder()
        .child(&preview_list(&rows, &editable, &edited))
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .css_classes(["flux-rename-list"])
        .build();
    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_start(16)
        .margin_end(16)
        .margin_top(12)
        .margin_bottom(16)
        .build();
    body.append(&form.stack);
    body.append(&list);
    body.append(&status);

    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    outer.append(&header);
    outer.append(&body);
    let dialog = adw::Dialog::builder()
        .title(tr("Rename Files"))
        .content_width(720)
        .content_height(680)
        .child(&outer)
        .default_widget(&rename)
        .focus_widget(&form.find)
        .build();

    let preview = Rc::new(Preview {
        taken: names_in_folders(&items),
        items,
        plans: RefCell::default(),
        rows,
        status,
        rename: rename.clone(),
        editable,
    });
    preview.update(&form);
    form.connect_changed({
        let (form, preview) = (Rc::downgrade(&form), preview.clone());
        move || {
            if let Some(form) = form.upgrade() {
                preview.update(&form);
            }
        }
    });
    edited.replace(Some(Box::new({
        let (form, preview) = (Rc::downgrade(&form), Rc::downgrade(&preview));
        move |index, text| {
            let (Some(form), Some(preview)) = (form.upgrade(), preview.upgrade()) else {
                return;
            };
            if let (Some(ai), Some(item)) = (&form.ai, preview.items.get(index)) {
                ai.set_name(index, item, text);
                preview.update(&form);
            }
        }
    })));

    cancel.connect_clicked({
        let dialog = dialog.downgrade();
        move |_| {
            if let Some(dialog) = dialog.upgrade() {
                dialog.close();
            }
        }
    });
    rename.connect_clicked({
        let dialog = dialog.downgrade();
        move |_| {
            on_rename(preview.pairs());
            if let Some(dialog) = dialog.upgrade() {
                dialog.close();
            }
        }
    });
    // The form lives as long as the window. Without it a running request stops.
    let form = RefCell::new(Some(form));
    dialog.connect_closed(move |_| {
        form.take();
    });
    dialog.present(parent);
}

impl Form {
    fn build(ai: Option<Rc<AiTab>>) -> Self {
        let entry = |title: &str| {
            adw::EntryRow::builder()
                .title(markup_tr(title))
                .activates_default(true)
                .build()
        };
        let find = entry("Find");
        let with = entry("Replace with");
        let match_case = adw::SwitchRow::builder()
            .title(markup_tr("Match case"))
            .build();
        let regex = adw::SwitchRow::builder()
            .title(markup_tr("Regular expression"))
            .build();

        let template = entry("New name");
        template.set_text("{name} {n}");
        for (field, label) in [("{name}", "Name"), ("{n}", "Number"), ("{date}", "Date")] {
            template.add_suffix(&field_button(&template, field, label));
        }
        let start = adw::SpinRow::with_range(0.0, 999_999.0, 1.0);
        start.set_title(&markup_tr("Start at"));
        start.set_value(1.0);
        let digits = adw::SpinRow::with_range(1.0, 8.0, 1.0);
        digits.set_title(&markup_tr("Digits"));
        digits.set_value(2.0);
        let now = chrono::Local::now();
        let examples = DATE_FORMATS.map(|format| now.format(format).to_string());
        let examples: Vec<&str> = examples.iter().map(String::as_str).collect();
        let date = adw::ComboRow::builder()
            .title(markup_tr("Date"))
            .subtitle(markup_tr("When the file was last changed"))
            .model(&gtk::StringList::new(&examples))
            .build();

        let stack = adw::ViewStack::builder().vhomogeneous(false).build();
        let page = |rows: &[&gtk::Widget]| {
            let group = adw::PreferencesGroup::new();
            rows.iter().for_each(|row| group.add(*row));
            group
        };
        stack.add_titled_with_icon(
            &page(&[
                find.upcast_ref(),
                with.upcast_ref(),
                match_case.upcast_ref(),
                regex.upcast_ref(),
            ]),
            Some("replace"),
            &tr("Find and Replace"),
            "flux-edit-find-symbolic",
        );
        stack.add_titled_with_icon(
            &page(&[
                template.upcast_ref(),
                start.upcast_ref(),
                digits.upcast_ref(),
                date.upcast_ref(),
            ]),
            Some("template"),
            &tr("New Name"),
            "flux-document-edit-symbolic",
        );
        if let Some(ai) = &ai {
            stack.add_titled_with_icon(&ai.root, Some("ai"), &tr("AI"), "flux-ai-symbolic");
        }
        Self {
            stack,
            find,
            with,
            match_case,
            regex,
            template,
            start,
            digits,
            date,
            ai,
        }
    }

    /// The AI tab, while it is the visible one.
    fn visible_ai(&self) -> Option<&Rc<AiTab>> {
        let visible = self.stack.visible_child_name()?;
        self.ai.as_ref().filter(|_| visible == "ai")
    }

    fn rule(&self) -> RenameRule {
        if let Some(ai) = self.visible_ai() {
            return ai.rule();
        }
        if self.stack.visible_child_name().as_deref() == Some("template") {
            RenameRule::Template {
                text: self.template.text().into(),
                start: self.start.value() as usize,
                digits: self.digits.value() as usize,
                date_format: DATE_FORMATS[self.date.selected() as usize % DATE_FORMATS.len()],
            }
        } else {
            RenameRule::Replace {
                find: self.find.text().into(),
                with: self.with.text().into(),
                match_case: self.match_case.is_active(),
                regex: self.regex.is_active(),
            }
        }
    }

    fn connect_changed(&self, changed: impl Fn() + Clone + 'static) {
        for entry in [&self.find, &self.with, &self.template] {
            let changed = changed.clone();
            entry.connect_changed(move |_| changed());
        }
        for switch in [&self.match_case, &self.regex] {
            let changed = changed.clone();
            switch.connect_active_notify(move |_| changed());
        }
        for spin in [&self.start, &self.digits] {
            let changed = changed.clone();
            spin.connect_value_notify(move |_| changed());
        }
        let on_date = changed.clone();
        self.date.connect_selected_notify(move |_| on_date());
        if let Some(ai) = &self.ai {
            ai.connect_changed(changed.clone());
        }
        self.stack
            .connect_visible_child_name_notify(move |_| changed());
    }
}

/// Puts `field` where the cursor is.
fn field_button(entry: &adw::EntryRow, field: &'static str, label: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(tr(label))
        .valign(gtk::Align::Center)
        .focusable(false)
        .css_classes(["flat"])
        .build();
    let entry = entry.downgrade();
    button.connect_clicked(move |_| {
        let Some(entry) = entry.upgrade() else {
            return;
        };
        let mut position = entry.position();
        entry.insert_text(field, &mut position);
        entry.set_position(position);
    });
    button
}

impl Preview {
    fn update(&self, form: &Form) {
        let editable = form.visible_ai().is_some();
        let busy = form.visible_ai().is_some_and(|ai| ai.is_running());
        let plans = match plan_names(&self.items, &form.rule(), &self.taken) {
            Ok(plans) => plans,
            Err(_) => {
                self.show_status(&tr("The regular expression is not valid"), true);
                self.rename.set_sensitive(false);
                return;
            }
        };
        let redraw = self.editable.replace(editable) != editable;
        self.show_plans(&plans, redraw);

        let problems = plans.iter().filter(|p| p.problem.is_some()).count() as u64;
        let changes = plans.iter().filter(|p| p.changes()).count() as u64;
        if problems > 0 {
            let text = ntr(
                "1 name cannot be used, nothing is renamed until it is fixed",
                "{} names cannot be used, nothing is renamed until they are fixed",
                problems,
            );
            self.show_status(&text.replace("{}", &problems.to_string()), true);
        } else {
            let text = ntr("1 file gets a new name", "{} files get a new name", changes);
            self.show_status(&text.replace("{}", &changes.to_string()), false);
        }
        self.rename
            .set_sensitive(problems == 0 && changes > 0 && !busy);
        self.plans.replace(plans);
    }

    /// Only touches the rows that differ, so the list keeps its scroll position.
    fn show_plans(&self, plans: &[RenamePlan], redraw: bool) {
        let shown = self.plans.borrow();
        if shown.is_empty() {
            let rows: Vec<_> = plans
                .iter()
                .cloned()
                .map(glib::BoxedAnyObject::new)
                .collect();
            self.rows.splice(0, 0, &rows);
            return;
        }
        for (i, (old, new)) in shown.iter().zip(plans).enumerate() {
            if redraw || old != new {
                let row = glib::BoxedAnyObject::new(new.clone());
                self.rows.splice(i as u32, 1, &[row]);
            }
        }
    }

    fn show_status(&self, text: &str, is_error: bool) {
        self.status.set_text(text);
        self.status.set_css_classes(&[if is_error {
            "flux-rename-problem"
        } else {
            "dim-label"
        }]);
    }

    fn pairs(&self) -> Vec<(PathBuf, PathBuf)> {
        let plans = self.plans.borrow();
        let changed = self.items.iter().zip(plans.iter());
        changed
            .filter(|(_, plan)| plan.changes())
            .map(|(item, plan)| (item.path.clone(), item.path.with_file_name(&plan.new)))
            .collect()
    }
}

type OnEdit = Rc<RefCell<Option<Box<dyn Fn(usize, &str)>>>>;

fn preview_list(
    rows: &gio::ListStore,
    editable: &Rc<Cell<bool>>,
    edited: &OnEdit,
) -> gtk::ListView {
    let factory = gtk::SignalListItemFactory::new();
    let edited = edited.clone();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = |classes: &[&str]| {
            gtk::Label::builder()
                .xalign(0.0)
                .hexpand(true)
                .width_chars(1)
                .ellipsize(gtk::pango::EllipsizeMode::Middle)
                .css_classes(classes.iter().map(|c| c.to_string()).collect::<Vec<_>>())
                .build()
        };
        let row = gtk::Box::builder()
            .spacing(12)
            .homogeneous(true)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(6)
            .margin_end(6)
            .build();
        row.append(&label(&["dim-label"]));
        row.append(&NameCell::build(item, label(&[]), &edited));
        item.set_child(Some(&row));
    });
    let editable = editable.clone();
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let (Some(row), Some(plan)) = (
            item.child(),
            item.item().and_downcast::<glib::BoxedAnyObject>(),
        ) else {
            return;
        };
        let plan = plan.borrow::<RenamePlan>();
        let old = row.first_child().and_downcast::<gtk::Label>();
        let cell = row.last_child().and_downcast::<gtk::Stack>();
        if let (Some(old), Some(cell)) = (old, cell.and_then(NameCell::of)) {
            old.set_text(&plan.old);
            old.set_tooltip_text(Some(&plan.old));
            let (text, class) = match plan.problem {
                Some(problem) => (
                    format!("{} ({})", plan.new, problem_text(problem)),
                    "flux-rename-problem",
                ),
                None if plan.changes() => (plan.new.clone(), "accent"),
                None => (plan.new.clone(), "dim-label"),
            };
            cell.label.set_text(&text);
            cell.label.set_tooltip_text(Some(&text));
            cell.label.set_css_classes(&[class]);
            cell.pencil.set_visible(editable.get());
            cell.entry.set_text(&plan.new);
            cell.stack.set_visible_child_name("label");
        }
    });
    gtk::ListView::builder()
        .model(&gtk::NoSelection::new(Some(rows.clone())))
        .factory(&factory)
        .css_classes(["flux-rename-preview"])
        .build()
}

/// A new name, with a pencil that turns it into an entry.
struct NameCell {
    stack: gtk::Stack,
    label: gtk::Label,
    pencil: gtk::Button,
    entry: gtk::Entry,
}

impl NameCell {
    fn build(item: &gtk::ListItem, label: gtk::Label, edited: &OnEdit) -> gtk::Stack {
        let pencil = gtk::Button::builder()
            .icon_name("flux-document-edit-symbolic")
            .tooltip_text(tr("Change this name"))
            .valign(gtk::Align::Center)
            .css_classes(["flat", "flux-rename-pencil"])
            .build();
        let shown = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        shown.append(&label);
        shown.append(&pencil);
        let entry = gtk::Entry::builder().hexpand(true).width_chars(1).build();
        let stack = gtk::Stack::builder().vhomogeneous(false).build();
        stack.add_named(&shown, Some("label"));
        stack.add_named(&entry, Some("entry"));

        pencil.connect_clicked({
            let (stack, entry) = (stack.downgrade(), entry.downgrade());
            move |_| {
                if let (Some(stack), Some(entry)) = (stack.upgrade(), entry.upgrade()) {
                    stack.set_visible_child_name("entry");
                    entry.grab_focus();
                }
            }
        });
        let commit = {
            let (stack, item, edited) = (stack.downgrade(), item.downgrade(), edited.clone());
            move |text: String| {
                let (Some(stack), Some(item)) = (stack.upgrade(), item.upgrade()) else {
                    return;
                };
                if stack.visible_child_name().as_deref() != Some("entry") {
                    return;
                }
                stack.set_visible_child_name("label");
                // The row may be replaced now, which must wait until its entry is done.
                let (position, edited) = (item.position() as usize, edited.clone());
                glib::idle_add_local_once(move || {
                    if let Some(edited) = &*edited.borrow() {
                        edited(position, &text);
                    }
                });
            }
        };
        let on_enter = commit.clone();
        entry.connect_activate(move |entry| on_enter(entry.text().into()));
        let focus = gtk::EventControllerFocus::new();
        let left = entry.downgrade();
        focus.connect_leave(move |_| {
            if let Some(entry) = left.upgrade() {
                commit(entry.text().into());
            }
        });
        entry.add_controller(focus);
        stack
    }

    fn of(stack: gtk::Stack) -> Option<Self> {
        let shown = stack.child_by_name("label")?;
        Some(Self {
            label: shown.first_child().and_downcast()?,
            pencil: shown.last_child().and_downcast()?,
            entry: stack.child_by_name("entry").and_downcast()?,
            stack,
        })
    }
}

fn problem_text(problem: NameProblem) -> String {
    match problem {
        NameProblem::Empty => tr("empty name"),
        NameProblem::Invalid => tr("a name cannot have a slash"),
        NameProblem::TooLong => tr("too long"),
        NameProblem::Twice => tr("used twice"),
        NameProblem::Taken => tr("already exists"),
    }
}

fn names_in_folders(items: &[RenameItem]) -> HashMap<PathBuf, HashSet<OsString>> {
    let mut folders = HashMap::new();
    for dir in items.iter().filter_map(|item| item.path.parent()) {
        folders.entry(dir.to_path_buf()).or_insert_with(|| {
            let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
            entries.map(|entry| entry.file_name()).collect()
        });
    }
    folders
}
