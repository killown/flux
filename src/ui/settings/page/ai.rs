//! Model servers that suggest file names, and how the names are written.

use crate::domain::model::{AiConfig, AiService, AppMsg, Config, NameStyle, SettingsMsg};
use crate::i18n::{markup_tr, ntr, tr};
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

const SAVE_DELAY: Duration = Duration::from_millis(400);
const STYLES: [NameStyle; 3] = [NameStyle::Words, NameStyle::Dashes, NameStyle::Underscores];

struct Page {
    config: RefCell<AiConfig>,
    group: adw::PreferencesGroup,
    rows: RefCell<Vec<gtk::Widget>>,
    save_pending: Cell<bool>,
}

pub fn build(config: &Config) -> adw::PreferencesPage {
    crate::hit!("build");
    let add = gtk::MenuButton::builder()
        .label(tr("Add"))
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    let services = adw::PreferencesGroup::builder()
        .title(markup_tr("Services"))
        .description(markup_tr(
            "Select pictures, videos or documents and rename them together to get names from a model. Works with a model on this computer or with an online service.",
        ))
        .header_suffix(&add)
        .build();
    let page = Rc::new(Page {
        config: RefCell::new(config.ai.clone()),
        group: services.clone(),
        rows: RefCell::default(),
        save_pending: Cell::new(false),
    });
    add.set_popover(Some(&add_menu(&page)));
    page.show_services(None);

    let view = adw::PreferencesPage::builder()
        .title(markup_tr("AI Names"))
        .icon_name("flux-ai-symbolic")
        .build();
    view.add(&services);
    view.add(&names_group(&page));
    view
}

/// Servers people are likely to have. The address can be changed afterwards.
fn add_menu(page: &Rc<Page>) -> gtk::Popover {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let popover = gtk::Popover::builder().child(&list).build();
    for (label, name, url) in [
        (
            tr("Ollama on this computer"),
            "Ollama",
            "http://localhost:11434/v1",
        ),
        (
            tr("LM Studio on this computer"),
            "LM Studio",
            "http://localhost:1234/v1",
        ),
        ("OpenAI".to_string(), "OpenAI", "https://api.openai.com/v1"),
        (tr("Other server"), "", "https://"),
    ] {
        let button = gtk::Button::builder()
            .label(label)
            .css_classes(["flat"])
            .build();
        let (page, popover) = (page.clone(), popover.downgrade());
        button.connect_clicked(move |_| {
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
            page.change(|config| {
                config.services.push(AiService {
                    name: name.to_string(),
                    url: url.to_string(),
                    ..Default::default()
                })
            });
            let last = page.config.borrow().services.len() - 1;
            page.show_services(Some(last));
        });
        list.append(&button);
    }
    popover
}

fn names_group(page: &Rc<Page>) -> adw::PreferencesGroup {
    let config = page.config.borrow().clone();
    let group = adw::PreferencesGroup::builder()
        .title(markup_tr("Names"))
        .build();

    let style = adw::ComboRow::builder()
        .title(markup_tr("Style"))
        .model(&gtk::StringList::new(&[
            "Beach at sunset",
            "beach-at-sunset",
            "beach_at_sunset",
        ]))
        .selected(STYLES.iter().position(|s| *s == config.style).unwrap_or(0) as u32)
        .build();
    let saved = page.clone();
    style.connect_selected_notify(move |row| {
        let style = STYLES[row.selected() as usize % STYLES.len()];
        saved.change(|config| config.style = style);
    });
    group.add(&style);

    let language = entry(&tr("Language, English when empty"), &config.language);
    let saved = page.clone();
    language.connect_changed(move |row| {
        let text = row.text().to_string();
        saved.change(|config| config.language = text);
    });
    group.add(&language);

    let instruction = entry(&tr("Extra instruction for the model"), &config.instruction);
    let saved = page.clone();
    instruction.connect_changed(move |row| {
        let text = row.text().to_string();
        saved.change(|config| config.instruction = text);
    });
    group.add(&instruction);
    group
}

fn entry(title: &str, text: &str) -> adw::EntryRow {
    adw::EntryRow::builder()
        .title(glib::markup_escape_text(title))
        .text(text)
        .build()
}

impl Page {
    fn change(self: &Rc<Self>, change: impl FnOnce(&mut AiConfig)) {
        change(&mut self.config.borrow_mut());
        if self.save_pending.replace(true) {
            return;
        }
        let page = self.clone();
        glib::timeout_add_local_once(SAVE_DELAY, move || {
            page.save_pending.set(false);
            if let Some(sender) = crate::infra::SENDER.get() {
                let config = page.config.borrow().clone();
                let _ = sender.send(AppMsg::Settings(SettingsMsg::SetAi(config)));
            }
        });
    }

    fn change_service(self: &Rc<Self>, index: usize, change: impl FnOnce(&mut AiService)) {
        self.change(|config| {
            if let Some(service) = config.services.get_mut(index) {
                change(service);
            }
        });
    }

    fn service(&self, index: usize) -> AiService {
        let config = self.config.borrow();
        config.services.get(index).cloned().unwrap_or_default()
    }

    fn show_services(self: &Rc<Self>, open: Option<usize>) {
        for row in self.rows.take() {
            self.group.remove(&row);
        }
        let services = self.config.borrow().services.clone();
        let mut rows: Vec<gtk::Widget> = Vec::new();
        if services.is_empty() {
            let row = adw::ActionRow::builder()
                .title(markup_tr("No service yet"))
                .css_classes(["dim-label"])
                .build();
            rows.push(row.upcast());
        }
        for (index, service) in services.iter().enumerate() {
            rows.push(
                self.service_row(index, service, open == Some(index))
                    .upcast(),
            );
        }
        for row in &rows {
            self.group.add(row);
        }
        self.rows.replace(rows);
    }

    fn service_row(
        self: &Rc<Self>,
        index: usize,
        service: &AiService,
        open: bool,
    ) -> adw::ExpanderRow {
        let row = adw::ExpanderRow::builder()
            .title(glib::markup_escape_text(&service.name))
            .subtitle(glib::markup_escape_text(&service.model))
            .expanded(open)
            .build();
        let models = gtk::MenuButton::builder()
            .icon_name("flux-pan-down-symbolic")
            .valign(gtk::Align::Center)
            .tooltip_text(tr("Models on this server"))
            .css_classes(["flat"])
            .sensitive(false)
            .build();
        let test = gtk::Button::builder()
            .label(tr("Test"))
            .valign(gtk::Align::Center)
            .build();
        let remove = gtk::Button::builder()
            .icon_name("flux-user-trash-symbolic")
            .valign(gtk::Align::Center)
            .tooltip_text(tr("Remove this service"))
            .css_classes(["flat"])
            .build();
        row.add_suffix(&test);
        row.add_suffix(&remove);

        let name = entry(&tr("Name"), &service.name);
        let url = entry(&tr("Address"), &service.url);
        let model = entry(&tr("Model that understands pictures"), &service.model);
        model.add_suffix(&models);
        let key = adw::PasswordEntryRow::builder()
            .title(key_title(service.has_key))
            .show_apply_button(true)
            .build();
        row.add_row(&name);
        row.add_row(&url);
        row.add_row(&key);
        row.add_row(&model);

        name.connect_changed({
            let (page, row) = (self.clone(), row.downgrade());
            move |entry| {
                let text = entry.text().to_string();
                if let Some(row) = row.upgrade() {
                    row.set_title(&glib::markup_escape_text(&text));
                }
                page.change_service(index, |service| service.name = text);
            }
        });
        url.connect_changed({
            let (page, key) = (self.clone(), key.downgrade());
            move |entry| {
                let text = entry.text().trim().to_string();
                // A key is saved for one address only.
                page.change_service(index, |service| {
                    service.url = text;
                    service.has_key = false;
                });
                if let Some(key) = key.upgrade() {
                    key.set_title(&key_title(false));
                }
            }
        });
        model.connect_changed({
            let (page, row) = (self.clone(), row.downgrade());
            move |entry| {
                let text = entry.text().trim().to_string();
                if let Some(row) = row.upgrade() {
                    row.set_subtitle(&glib::markup_escape_text(&text));
                }
                page.change_service(index, |service| service.model = text);
            }
        });
        key.connect_apply({
            let page = self.clone();
            move |entry| page.save_key(index, entry)
        });
        test.connect_clicked({
            let (page, row, model) = (self.clone(), row.downgrade(), model.downgrade());
            move |button| {
                if let (Some(row), Some(model)) = (row.upgrade(), model.upgrade()) {
                    page.test(index, button, &row, &model, &models);
                }
            }
        });
        remove.connect_clicked({
            let page = self.clone();
            move |_| page.remove(index)
        });
        row
    }

    fn save_key(self: &Rc<Self>, index: usize, entry: &adw::PasswordEntryRow) {
        let (page, entry) = (self.clone(), entry.clone());
        let url = self.service(index).url;
        let key = entry.text().trim().to_string();
        glib::spawn_future_local(async move {
            let has_key = !key.is_empty();
            let address = url.clone();
            let saved =
                relm4::spawn(
                    async move { crate::infra::keyring::save_ai_key(&address, &key).await },
                );
            match saved.await {
                Ok(Ok(())) if page.service(index).url == url => {
                    page.change_service(index, |service| service.has_key = has_key);
                    entry.set_text("");
                    entry.set_title(&key_title(has_key));
                }
                Ok(Err(error)) => {
                    let text = format!("{}: {error}", tr("The key was not saved"));
                    entry.set_title(&glib::markup_escape_text(&text));
                }
                _ => {}
            }
        });
    }

    fn remove(self: &Rc<Self>, index: usize) {
        let service = self.service(index);
        self.change(|config| {
            if index < config.services.len() {
                config.services.remove(index);
            }
            config.selected = 0;
        });
        let services = &self.config.borrow().services;
        if service.has_key && !services.iter().any(|other| other.url == service.url) {
            relm4::spawn(async move {
                if let Err(error) = crate::infra::keyring::save_ai_key(&service.url, "").await {
                    eprintln!("[flux] could not delete an API key: {error}");
                }
            });
        }
        // Not while the button of this row is still being handled.
        let page = self.clone();
        glib::idle_add_local_once(move || page.show_services(None));
    }

    /// Asks the server for its models, which also shows that address and key are right.
    fn test(
        self: &Rc<Self>,
        index: usize,
        button: &gtk::Button,
        row: &adw::ExpanderRow,
        model: &adw::EntryRow,
        models: &gtk::MenuButton,
    ) {
        let service = self.service(index);
        button.set_sensitive(false);
        row.set_subtitle(&markup_tr("Connecting…"));
        let (button, row, model) = (button.clone(), row.clone(), model.clone());
        let models = models.clone();
        glib::spawn_future_local(async move {
            let request = relm4::spawn(async move {
                let key = if service.has_key {
                    crate::infra::keyring::lookup_ai_key(&service.url).await?
                } else {
                    None
                };
                crate::infra::ai::list_models(&service, key.as_deref()).await
            });
            let result = request.await.unwrap_or_else(|e| Err(e.to_string()));
            button.set_sensitive(true);
            let text = match result {
                Ok(names) => {
                    let count = names.len() as u64;
                    if let ([only], true) = (names.as_slice(), model.text().is_empty()) {
                        model.set_text(only);
                    }
                    models.set_sensitive(!names.is_empty());
                    models.set_popover(Some(&model_menu(&names, &model)));
                    if model.text().is_empty() {
                        row.set_expanded(true);
                    }
                    ntr("Works, 1 model", "Works, {} models", count)
                        .replace("{}", &count.to_string())
                }
                Err(error) => error,
            };
            row.set_subtitle(&glib::markup_escape_text(&text));
        });
    }
}

fn key_title(has_key: bool) -> glib::GString {
    if has_key {
        markup_tr("API key (saved in the keyring)")
    } else {
        markup_tr("API key, only if the service needs one")
    }
}

fn model_menu(names: &[String], entry: &adw::EntryRow) -> gtk::Popover {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let scroller = gtk::ScrolledWindow::builder()
        .child(&list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(320)
        .build();
    let popover = gtk::Popover::builder().child(&scroller).build();
    for name in names {
        let button = gtk::Button::builder()
            .label(name)
            .css_classes(["flat"])
            .build();
        let (name, entry, popover) = (name.clone(), entry.downgrade(), popover.downgrade());
        button.connect_clicked(move |_| {
            if let Some(entry) = entry.upgrade() {
                entry.set_text(&name);
            }
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
        });
        list.append(&button);
    }
    popover
}
