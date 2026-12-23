//! The tab of the rename window that asks a model for names.

use crate::domain::model::bulk_rename::split_extension;
use crate::domain::model::{
    AiConfig, AiService, AppMsg, NameStyle, RenameItem, RenameRule, SettingsMsg,
};
use crate::i18n::{markup_tr, ntr, tr};
use adw::prelude::*;
use futures::channel::mpsc;
use futures::StreamExt;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// Give up when the first files all fail.
const MAX_FAILURES: usize = 3;
/// Hosted services answer several requests at once, a local model works on one.
const PARALLEL_REQUESTS: usize = 3;

type Task = tokio::task::JoinHandle<()>;

struct Answer {
    index: usize,
    from_model: bool,
    name: Result<String, String>,
}

pub struct AiTab {
    pub root: gtk::Box,
    config: RefCell<AiConfig>,
    service: adw::ComboRow,
    button: gtk::Button,
    notice: gtk::Label,
    /// Position and path of every file the model can name.
    files: Vec<(usize, PathBuf)>,
    pictures: usize,
    videos: usize,
    /// Named from their tags, without the model.
    songs: Vec<(usize, PathBuf)>,
    others: usize,
    names: RefCell<Vec<Option<String>>>,
    task: RefCell<Option<Task>>,
    failures: Cell<usize>,
    changed: RefCell<Option<Rc<dyn Fn()>>>,
}

impl Drop for AiTab {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl AiTab {
    pub fn build(config: AiConfig, items: &[RenameItem]) -> Rc<Self> {
        let (mut files, mut songs) = (Vec::new(), Vec::new());
        let (mut pictures, mut videos) = (0, 0);
        for (i, item) in items.iter().enumerate().filter(|(_, item)| !item.is_dir) {
            if crate::infra::song::is_song(&item.path) {
                songs.push((i, item.path.clone()));
                continue;
            }
            let (is_picture, is_video) = crate::utils::media::is_visual_media(&item.path);
            if is_picture || is_video || crate::infra::excerpt::is_document(&item.path) {
                pictures += usize::from(is_picture);
                videos += usize::from(is_video && !is_picture);
                files.push((i, item.path.clone()));
            }
        }

        let names: Vec<&str> = config.services.iter().map(service_label).collect();
        let button = gtk::Button::builder()
            .valign(gtk::Align::Center)
            .css_classes(["suggested-action"])
            .build();
        let service = adw::ComboRow::builder()
            .title(markup_tr("Service"))
            .model(&gtk::StringList::new(&names))
            .selected(config.selected.min(names.len().saturating_sub(1)) as u32)
            .build();
        service.add_suffix(&button);
        let group = adw::PreferencesGroup::new();
        group.add(&service);
        let notice = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .max_width_chars(60)
            .build();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.append(&group);
        root.append(&notice);

        let tab = Rc::new(Self {
            root,
            config: RefCell::new(config),
            service,
            button,
            notice,
            others: items.len() - files.len() - songs.len(),
            files,
            pictures,
            videos,
            songs,
            names: RefCell::new(vec![None; items.len()]),
            task: RefCell::default(),
            failures: Cell::new(0),
            changed: RefCell::default(),
        });
        tab.show_ready();
        let weak = Rc::downgrade(&tab);
        tab.service.connect_selected_notify(move |row| {
            if let Some(tab) = weak.upgrade() {
                tab.stop();
                tab.config.borrow_mut().selected = row.selected() as usize;
                if let Some(sender) = crate::infra::SENDER.get() {
                    let config = tab.config.borrow().clone();
                    let _ = sender.send(AppMsg::Settings(SettingsMsg::SetAi(config)));
                }
                tab.show_ready();
            }
        });
        let weak = Rc::downgrade(&tab);
        tab.button.connect_clicked(move |_| {
            if let Some(tab) = weak.upgrade() {
                if tab.is_running() {
                    tab.stop();
                    tab.show_ready();
                } else {
                    tab.start();
                }
                tab.notify();
            }
        });
        tab
    }

    /// `changed` runs when a name arrives.
    pub fn connect_changed(&self, changed: impl Fn() + 'static) {
        self.changed.replace(Some(Rc::new(changed)));
    }

    pub fn is_running(&self) -> bool {
        self.task.borrow().is_some()
    }

    pub fn rule(&self) -> RenameRule {
        RenameRule::Names {
            names: self.names.borrow().clone(),
            separator: match self.config.borrow().style {
                NameStyle::Words => ' ',
                NameStyle::Dashes => '-',
                NameStyle::Underscores => '_',
            },
        }
    }

    /// Takes a name typed by the user. Without one the file keeps its name.
    pub fn set_name(&self, index: usize, item: &RenameItem, text: &str) {
        let old = item.path.file_name().unwrap_or_default().to_string_lossy();
        let (old_stem, extension) = split_extension(&old, item.is_dir);
        let text = text.trim();
        let stem = text.strip_suffix(extension).unwrap_or(text);
        let name = (!stem.is_empty() && stem != old_stem).then(|| stem.to_string());
        if let Some(slot) = self.names.borrow_mut().get_mut(index) {
            *slot = name;
        }
    }

    fn selected(&self) -> Option<AiService> {
        let config = self.config.borrow();
        config.services.get(config.selected).cloned()
    }

    fn notify(&self) {
        let changed = self.changed.borrow().clone();
        if let Some(changed) = changed {
            changed();
        }
    }

    fn start(self: &Rc<Self>) {
        let Some(service) = self.selected() else {
            return;
        };
        self.names.borrow_mut().fill(None);
        self.failures.set(0);
        self.button.set_label(&tr("Stop"));
        self.button.remove_css_class("suggested-action");
        self.show_progress(0);

        let config = self.config.borrow().clone();
        let (answers, mut received) = mpsc::unbounded::<Answer>();
        let task = relm4::spawn(find_names(
            config,
            service,
            self.songs.clone(),
            self.files.clone(),
            answers,
        ));
        self.task.replace(Some(task));

        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let (mut done, mut last_error) = (0, None);
            let (mut asked, mut refused) = (0, 0);
            while let Some(answer) = received.next().await {
                let Some(tab) = weak.upgrade() else {
                    return;
                };
                done += 1;
                asked += usize::from(answer.from_model);
                match answer.name {
                    Ok(name) => tab.names.borrow_mut()[answer.index] = Some(name),
                    Err(error) => {
                        tab.failures.set(tab.failures.get() + 1);
                        refused += usize::from(answer.from_model);
                        last_error = Some(error);
                    }
                }
                if refused == asked && asked >= MAX_FAILURES {
                    break;
                }
                tab.show_progress(done);
                tab.notify();
            }
            // A stopped run ends here too, and its button already says so.
            let Some(tab) = weak.upgrade().filter(|_| done > 0) else {
                return;
            };
            if tab.is_running() {
                tab.stop();
                tab.show_done(last_error);
                tab.notify();
            }
        });
    }

    fn stop(&self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }

    fn show_ready(&self) {
        self.button.set_label(&tr("Suggest Names"));
        self.button.add_css_class("suggested-action");
        let Some(service) = self.selected() else {
            return;
        };
        let mut problem = true;
        let text = if self.files.is_empty() && self.songs.is_empty() {
            tr("Names can only be suggested for pictures, videos, songs and documents")
        } else if !self.files.is_empty() && service.model.trim().is_empty() {
            tr("Choose a model for this service in Preferences")
        } else {
            problem = false;
            self.describe_target(&service)
        };
        self.button.set_sensitive(!problem);
        self.show_notice(&text, false);
    }

    /// Says where the files go before anything is sent.
    fn describe_target(&self, service: &AiService) -> String {
        let count_text = |one, many, count: usize| {
            ntr(one, many, count as u64).replace("{}", &count.to_string())
        };
        let mut lines = Vec::new();
        if self.files.is_empty() {
            // Nothing leaves Flux.
        } else if service.is_local() {
            lines.push(count_text(
                "1 file goes to the model on this computer.",
                "{} files go to the model on this computer.",
                self.files.len(),
            ));
        } else {
            if self.pictures > 0 {
                lines.push(count_text(
                    "A smaller copy of 1 picture will be sent to {host}.",
                    "Smaller copies of {} pictures will be sent to {host}.",
                    self.pictures,
                ));
            }
            if self.videos > 0 {
                lines.push(count_text(
                    "A few frames of 1 video will be sent to {host}.",
                    "A few frames of each of {} videos will be sent to {host}.",
                    self.videos,
                ));
            }
            let documents = self.files.len() - self.pictures - self.videos;
            if documents > 0 {
                lines.push(count_text(
                    "The beginning of 1 document will be sent to {host}.",
                    "The beginning of {} documents will be sent to {host}.",
                    documents,
                ));
            }
        }
        // Files leave through the local server when the model runs elsewhere.
        let host = if service.is_on_loopback() {
            tr("the cloud service behind this model")
        } else {
            service.host().to_string()
        };
        if !self.files.is_empty() && !service.is_on_loopback() && !service.is_encrypted() {
            lines.push(tr("The connection is not encrypted."));
        }
        if !self.songs.is_empty() {
            lines.push(count_text(
                "1 song gets its name from its own tags.",
                "{} songs get their names from their own tags.",
                self.songs.len(),
            ));
        }
        if self.others > 0 {
            lines.push(count_text(
                "1 other file keeps its name.",
                "{} other files keep their names.",
                self.others,
            ));
        }
        lines.join("\n").replace("{host}", &host)
    }

    fn show_progress(&self, done: usize) {
        let text = tr("Looked at {done} of {total} files…")
            .replace("{done}", &done.to_string())
            .replace(
                "{total}",
                &(self.files.len() + self.songs.len()).to_string(),
            );
        self.show_notice(&text, false);
    }

    fn show_done(&self, last_error: Option<String>) {
        self.button.set_label(&tr("Suggest Again"));
        match last_error {
            Some(error) if self.names.borrow().iter().all(Option::is_none) => {
                self.show_notice(&error, true)
            }
            Some(error) => {
                let failures = self.failures.get();
                let text = ntr(
                    "1 file got no name: {error}",
                    "{} files got no name: {error}",
                    failures as u64,
                );
                let text = text.replace("{}", &failures.to_string());
                self.show_notice(&text.replace("{error}", &error), true);
            }
            None => self.show_notice(
                &tr(
                    "Check the names. The pencil changes one, and an empty name keeps the old one.",
                ),
                false,
            ),
        }
    }

    fn show_notice(&self, text: &str, is_problem: bool) {
        self.notice.set_text(text);
        self.notice.set_css_classes(&[if is_problem {
            "flux-rename-problem"
        } else {
            "dim-label"
        }]);
    }
}

fn service_label(service: &AiService) -> &str {
    if service.name.trim().is_empty() {
        service.host()
    } else {
        service.name.trim()
    }
}

async fn find_names(
    config: AiConfig,
    service: AiService,
    songs: Vec<(usize, PathBuf)>,
    files: Vec<(usize, PathBuf)>,
    answers: mpsc::UnboundedSender<Answer>,
) {
    for (index, path) in songs {
        let _ = answers.unbounded_send(Answer {
            index,
            from_model: false,
            name: crate::infra::song::name_from_file(path, config.style).await,
        });
    }
    if !files.is_empty() {
        ask_for_names(config, service, files, answers).await;
    }
}

async fn ask_for_names(
    config: AiConfig,
    service: AiService,
    files: Vec<(usize, PathBuf)>,
    answers: mpsc::UnboundedSender<Answer>,
) {
    let key = if service.has_key {
        match crate::infra::keyring::lookup_ai_key(&service.url).await {
            Ok(key) => key,
            Err(error) => {
                for (index, _) in files {
                    let _ = answers.unbounded_send(Answer {
                        index,
                        from_model: true,
                        name: Err(error.clone()),
                    });
                }
                return;
            }
        }
    } else {
        None
    };
    let parallel = if service.is_on_loopback() {
        1
    } else {
        PARALLEL_REQUESTS
    };
    let (config, service, key) = (&config, &service, key.as_deref());
    let mut names = futures::stream::iter(files)
        .map(|(index, path)| async move {
            let name = crate::infra::ai::suggest_name(config, service, key, path).await;
            Answer {
                index,
                from_model: true,
                name,
            }
        })
        .buffer_unordered(parallel);
    while let Some(answer) = names.next().await {
        let _ = answers.unbounded_send(answer);
    }
}
