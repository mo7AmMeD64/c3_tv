use crate::bridge::Bridge;
use crate::i18n::{self, Lang, Txt};
use crate::{AppWindow, Card};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

const CARD_H: f32 = 104.0;
const INFO_H: f32 = 150.0;
const GAP: f32 = 12.0;

#[derive(Clone)]
struct Row {
    title: String,
    subtitle: String,
    kind: &'static str,
    badge: String,
    active: bool,
    progress: f32,
    header: String,
    action: Action,
}

#[derive(Clone)]
enum Action {
    None,
    Nav(&'static str),
    OpenDetails {
        provider: String,
        url: String,
        title: String,
    },
    Play {
        provider: String,
        url: String,
        episode: i64,
    },
    Resume(HistoryEntry),
    ToggleFavorite {
        provider: String,
        url: String,
        title: String,
    },
    RemoveRepo {
        url: String,
    },
    Repo {
        url: String,
        name: String,
    },
    Install {
        repo: String,
        internal: String,
    },
    UpdateAll,
    ReloadExtensions,
    ToggleLanguage,
}

#[derive(Clone)]
struct HistoryEntry {
    provider: String,
    url: String,
    title: String,
    poster_url: String,
    type_: String,
    season: Option<i64>,
    episode: Option<i64>,
    episode_title: String,
    data: String,
    subtitle: String,
    resume_key: String,
}

enum Request {
    Home,
    Search,
    Details {
        provider: String,
        url: String,
        title: String,
    },
    Favorites,
    History,
    Sources,
    Repo {
        url: String,
        name: String,
    },
}

struct Msg {
    gen: u64,
    request: Option<Request>,
    method: String,
    result: Result<Value, String>,
}

struct App {
    ui: AppWindow,
    bridge: Arc<Bridge>,
    lang: Lang,
    screen: String,
    rows: Vec<Row>,
    home_rows: Option<Vec<Row>>,
    search_rows: Vec<Row>,
    repo: Option<(String, String)>,
    query: String,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    generation: u64,
    settings_path: Option<PathBuf>,
}

impl Row {
    fn info(title: &str, subtitle: &str) -> Row {
        Row {
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            kind: "info",
            badge: String::new(),
            active: false,
            progress: 0.0,
            header: String::new(),
            action: Action::None,
        }
    }

    fn action(title: &str, subtitle: &str, action: Action) -> Row {
        Row {
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            kind: "action",
            badge: String::new(),
            active: false,
            progress: 0.0,
            header: String::new(),
            action,
        }
    }
}

fn s(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn opt_i(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(Value::as_i64)
}

fn type_label<'a>(kind: &str, t: &'a Txt) -> &'a str {
    match kind {
        "Movie" | "AnimeMovie" | "Live" | "Documentary" | "Music" => t.movie,
        "TvSeries" | "AsianDrama" | "Cartoon" | "Others" => t.series,
        "Anime" | "OVA" | "AudioBook" => t.anime,
        _ => "",
    }
}

fn badge_for(kind: &str) -> &'static str {
    match kind {
        "TvSeries" | "AsianDrama" | "Cartoon" => "SER",
        "Anime" | "OVA" | "AnimeMovie" => "ANI",
        "" => "",
        _ => "MOV",
    }
}

fn trim_text(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max).collect();
    out.push('…');
    out
}

pub fn run(
    ui: AppWindow,
    bridge: Arc<Bridge>,
    lang: Lang,
    settings_path: Option<PathBuf>,
) -> Result<(), slint::platform::PlatformError> {
    let (tx, rx) = mpsc::channel();
    i18n::apply(&ui, lang);
    ui.set_version("1.0.1".into());

    let app = Rc::new(RefCell::new(App {
        ui: ui.clone_strong(),
        bridge,
        lang,
        screen: "home".into(),
        rows: Vec::new(),
        home_rows: None,
        search_rows: Vec::new(),
        repo: None,
        query: String::new(),
        tx,
        rx,
        generation: 0,
        settings_path,
    }));

    {
        let a = app.clone();
        ui.on_nav(move |name: SharedString| a.borrow_mut().go_screen(name.as_str()));
    }
    {
        let a = app.clone();
        ui.on_activate(move |index: i32| a.borrow_mut().activate(index));
    }
    {
        let a = app.clone();
        ui.on_search(move |query: SharedString| a.borrow_mut().search(query.to_string()));
    }
    {
        let a = app.clone();
        ui.on_add_repo(move |url: SharedString| a.borrow_mut().add_repo(url.to_string()));
    }
    {
        let a = app.clone();
        ui.on_back(move || a.borrow_mut().go_screen("home"));
    }
    {
        let a = app.clone();
        ui.on_toggle_language(move || a.borrow_mut().toggle_language());
    }
    {
        let a = app.clone();
        ui.on_reload(move || a.borrow_mut().reload());
    }

    let timer = Timer::default();
    {
        let a = app.clone();
        timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
            a.borrow_mut().poll()
        });
    }

    app.borrow_mut().go_screen("home");
    let result = ui.run();
    timer.stop();
    result
}

impl App {
    fn t(&self) -> &'static Txt {
        i18n::strings(self.lang)
    }

    fn begin(&mut self, screen: &str, heading: &str) {
        self.screen = screen.to_string();
        self.ui.set_screen(screen.into());
        self.ui.set_heading(heading.into());
        self.ui.set_subtitle("".into());
        self.ui.set_status("".into());
        self.ui.set_loading(true);
        self.set_rows(Vec::new());
    }

    fn set_rows(&mut self, rows: Vec<Row>) {
        self.rows = rows;
        self.update_model();
    }

    fn update_model(&mut self) {
        let mut cards = Vec::with_capacity(self.rows.len());
        let mut y = 0.0f32;
        for row in &self.rows {
            let base = if row.kind == "info" { INFO_H } else { CARD_H };
            let height = if row.header.is_empty() {
                base
            } else {
                base + 46.0
            };
            cards.push(Card {
                title: row.title.clone().into(),
                subtitle: row.subtitle.clone().into(),
                kind: row.kind.into(),
                badge: row.badge.clone().into(),
                active: row.active,
                progress: row.progress,
                header: row.header.clone().into(),
                height,
                offset: y,
            });
            y += height + GAP;
        }
        let total = if y > 0.0 { y - GAP } else { 0.0 };
        self.ui.set_cards(ModelRc::from(Rc::new(VecModel::from(cards))));
        self.ui.set_content_height(total);
    }

    fn spawn(&self, gen: u64, request: Option<Request>, method: &str, params: Value) {
        let bridge = self.bridge.clone();
        let tx = self.tx.clone();
        let method = method.to_string();
        std::thread::spawn(move || {
            let result = bridge.call(&method, params);
            let _ = tx.send(Msg {
                gen,
                request,
                method,
                result,
            });
        });
    }

    fn request(&mut self, request: Request, method: &str, params: Value) {
        self.generation += 1;
        let gen = self.generation;
        self.spawn(gen, Some(request), method, params);
    }

    fn action(&mut self, method: &str, params: Value) {
        let gen = self.generation;
        self.spawn(gen, None, method, params);
    }

    fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            if let Some(request) = msg.request {
                if msg.gen != self.generation {
                    continue;
                }
                match msg.result {
                    Ok(data) => self.apply_screen(request, data),
                    Err(error) => self.screen_error(&error),
                }
            } else {
                match msg.result {
                    Ok(data) => self.apply_action(&msg.method, data),
                    Err(error) => self.action_error(&error),
                }
            }
        }
    }

    fn screen_error(&mut self, message: &str) {
        let t = self.t();
        self.ui.set_loading(false);
        self.ui
            .set_status(format!("{}: {}", t.error_prefix, message).into());
        self.set_rows(vec![Row::info(t.error_prefix, message)]);
    }

    fn action_error(&mut self, message: &str) {
        let t = self.t();
        self.ui
            .set_status(format!("{}: {}", t.error_prefix, message).into());
    }

    fn apply_screen(&mut self, request: Request, data: Value) {
        match request {
            Request::Home => self.apply_home(&data),
            Request::Search => self.apply_search(&data),
            Request::Details {
                provider,
                url,
                title,
            } => self.apply_details(&data, provider, url, title),
            Request::Favorites => self.apply_favorites(&data),
            Request::History => self.apply_history(&data),
            Request::Sources => self.apply_sources(&data),
            Request::Repo { url, name } => self.apply_repo(&data, url, name),
        }
    }

    fn go_screen(&mut self, name: &str) {
        match name {
            "home" => {
                let t = self.t();
                self.begin("home", t.home_title);
                if let Some(rows) = self.home_rows.clone() {
                    self.set_rows(rows);
                    self.ui.set_loading(false);
                } else {
                    self.request(Request::Home, "home", json!({}));
                }
            }
            "search" => {
                let t = self.t();
                self.begin("search", t.search_title);
                if self.search_rows.is_empty() {
                    self.search_rows = vec![self.search_card()];
                }
                self.set_rows(self.search_rows.clone());
                self.ui.set_loading(false);
            }
            "library" => {
                let t = self.t();
                self.begin("library", t.library_title);
                self.request(Request::Favorites, "favorites", json!({}));
            }
            "history" => {
                let t = self.t();
                self.begin("history", t.history_title);
                self.request(Request::History, "history", json!({}));
            }
            "sources" => self.load_sources(),
            "settings" => self.show_settings(),
            _ => {}
        }
    }

    fn reload(&mut self) {
        self.action("reloadExtensions", json!({}));
    }

    fn reload_current(&mut self) {
        match self.screen.as_str() {
            "home" => {
                self.home_rows = None;
                self.go_screen("home");
            }
            "sources" => self.load_sources(),
            "library" => self.go_screen("library"),
            "history" => self.go_screen("history"),
            "repo" => {
                if let Some((url, name)) = self.repo.clone() {
                    self.load_repo(url, name);
                } else {
                    self.load_sources();
                }
            }
            "settings" => self.show_settings(),
            _ => {}
        }
    }

    fn search_card(&self) -> Row {
        let t = self.t();
        Row {
            title: t.search_again.to_string(),
            subtitle: self.query.clone(),
            kind: "search",
            badge: String::new(),
            active: false,
            progress: 0.0,
            header: String::new(),
            action: Action::None,
        }
    }

    fn search(&mut self, query: String) {
        let t = self.t();
        self.query = query.clone();
        self.begin("search", t.search_title);
        self.ui.set_subtitle(query.clone().into());
        self.request(Request::Search, "search", json!({ "query": query }));
    }

    fn add_repo(&mut self, url: String) {
        let url = url.trim().to_string();
        if url.is_empty() {
            return;
        }
        self.action("addRepository", json!({ "url": url }));
    }

    fn load_sources(&mut self) {
        let t = self.t();
        self.begin("sources", t.sources_title);
        self.request(Request::Sources, "sources", json!({}));
    }

    fn load_repo(&mut self, url: String, name: String) {
        let t = self.t();
        self.repo = Some((url.clone(), name.clone()));
        self.begin("repo", t.sources_title);
        self.ui.set_heading(name.clone().into());
        self.ui.set_subtitle(url.clone().into());
        self.request(
            Request::Repo {
                url: url.clone(),
                name,
            },
            "repoPlugins",
            json!({ "url": url }),
        );
    }

    fn load_details(&mut self, provider: String, url: String, title: String) {
        let t = self.t();
        self.begin("details", t.details_title);
        self.ui.set_heading(title.clone().into());
        self.ui.set_subtitle(provider.clone().into());
        self.request(
            Request::Details {
                provider: provider.clone(),
                url: url.clone(),
                title,
            },
            "load",
            json!({ "provider": provider, "url": url }),
        );
    }

    fn show_settings(&mut self) {
        let t = self.t();
        self.begin("settings", t.settings_title);
        let version = format!("{} 1.0.1", t.version);
        self.set_rows(vec![
            Row::action(t.language, t.language_value, Action::ToggleLanguage),
            Row::info(t.about, t.about_text),
            Row::info("C3 TV", &version),
        ]);
        self.ui.set_loading(false);
    }

    fn toggle_language(&mut self) {
        self.lang = self.lang.toggle();
        i18n::apply(&self.ui, self.lang);
        self.save_settings();
        self.action("setLanguage", json!({ "tag": self.lang.code() }));
        self.home_rows = None;
        self.search_rows.clear();
        match self.screen.as_str() {
            "settings" => self.show_settings(),
            "sources" => self.load_sources(),
            "library" => self.go_screen("library"),
            "history" => self.go_screen("history"),
            "repo" => {
                if let Some((url, name)) = self.repo.clone() {
                    self.load_repo(url, name);
                } else {
                    self.load_sources();
                }
            }
            _ => self.go_screen("home"),
        }
    }

    fn save_settings(&self) {
        let Some(path) = &self.settings_path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, json!({ "lang": self.lang.code() }).to_string());
    }

    fn activate(&mut self, index: i32) {
        let action = self
            .rows
            .get(index.max(0) as usize)
            .map(|row| row.action.clone());
        if let Some(action) = action {
            self.do_action(action);
        }
    }

    fn do_action(&mut self, action: Action) {
        match action {
            Action::None => {}
            Action::Nav(name) => self.go_screen(name),
            Action::OpenDetails {
                provider,
                url,
                title,
            } => self.load_details(provider, url, title),
            Action::Play {
                provider,
                url,
                episode,
            } => self.action(
                "openPlayer",
                json!({ "provider": provider, "url": url, "episode": episode }),
            ),
            Action::Resume(entry) => self.action(
                "openPlayerHistory",
                json!({
                    "provider": entry.provider,
                    "url": entry.url,
                    "title": entry.title,
                    "posterUrl": entry.poster_url,
                    "type": entry.type_,
                    "season": entry.season,
                    "episode": entry.episode,
                    "episodeTitle": entry.episode_title,
                    "data": entry.data,
                    "subtitle": entry.subtitle,
                    "resumeKey": entry.resume_key,
                }),
            ),
            Action::ToggleFavorite {
                provider,
                url,
                title,
            } => self.action(
                "toggleFavorite",
                json!({ "provider": provider, "url": url, "title": title }),
            ),
            Action::RemoveRepo { url } => {
                self.action("removeRepository", json!({ "url": url }))
            }
            Action::Repo { url, name } => self.load_repo(url, name),
            Action::Install { repo, internal } => {
                self.action("install", json!({ "repo": repo, "internal": internal }))
            }
            Action::UpdateAll => self.action("updateAll", json!({})),
            Action::ReloadExtensions => self.action("reloadExtensions", json!({})),
            Action::ToggleLanguage => self.toggle_language(),
        }
    }

    fn apply_action(&mut self, method: &str, data: Value) {
        let t = self.t();
        match method {
            "addRepository" => self.go_screen("sources"),
            "removeRepository" => {
                self.repo = None;
                self.go_screen("sources");
            }
            "install" => {
                if let Some((url, name)) = self.repo.clone() {
                    self.load_repo(url, name);
                }
            }
            "uninstall" => self.go_screen("sources"),
            "updateAll" => {
                let count = data.get("updated").and_then(Value::as_i64).unwrap_or(0);
                self.ui
                    .set_status(format!("{}: {}", t.done, count).into());
                self.reload_current();
            }
            "reloadExtensions" => {
                self.ui.set_status(t.done.into());
                self.reload_current();
            }
            "toggleFavorite" => {
                let favorite = data
                    .get("favorite")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                for row in &mut self.rows {
                    if let Action::ToggleFavorite { .. } = row.action {
                        row.active = favorite;
                        row.title = if favorite {
                            t.favorite_remove.to_string()
                        } else {
                            t.favorite_add.to_string()
                        };
                        row.badge = if favorite { "✓".into() } else { String::new() };
                    }
                }
                self.update_model();
            }
            _ => {}
        }
    }

    fn item_row(&self, item: &Value) -> Row {
        let t = self.t();
        let title = s(item, "title");
        let provider = s(item, "provider");
        let url = s(item, "url");
        let kind = s(item, "type");
        let mut bits: Vec<String> = Vec::new();
        if let Some(year) = opt_i(item, "year") {
            bits.push(year.to_string());
        }
        let label = type_label(&kind, t);
        if !label.is_empty() {
            bits.push(label.to_string());
        }
        if let Some(score) = item.get("score").and_then(Value::as_f64) {
            if score > 0.0 {
                bits.push(format!("{:.1}", score));
            }
        }
        Row {
            title: title.clone(),
            subtitle: bits.join(" • "),
            kind: "item",
            badge: badge_for(&kind).to_string(),
            active: false,
            progress: 0.0,
            header: String::new(),
            action: Action::OpenDetails {
                provider,
                url,
                title,
            },
        }
    }

    fn apply_home(&mut self, data: &Value) {
        let t = self.t();
        let providers = data.get("providers").and_then(Value::as_i64).unwrap_or(0);
        let mut rows = Vec::new();
        if providers == 0 {
            rows.push(Row::info(t.no_providers, t.open_sources));
            rows.push(Row::action(t.open_sources, "", Action::Nav("sources")));
        } else if let Some(sections) = data.get("sections").and_then(Value::as_array) {
            for section in sections {
                let provider = s(section, "provider");
                let title = s(section, "title");
                let header = if title.is_empty() {
                    provider
                } else {
                    format!("{} • {}", provider, title)
                };
                if let Some(items) = section.get("items").and_then(Value::as_array) {
                    for (index, item) in items.iter().enumerate() {
                        let mut row = self.item_row(item);
                        if index == 0 {
                            row.header = header.clone();
                        }
                        rows.push(row);
                    }
                }
            }
            if rows.is_empty() {
                rows.push(Row::info(t.empty, ""));
            }
        }
        self.home_rows = Some(rows.clone());
        self.set_rows(rows);
        self.ui.set_loading(false);
    }

    fn apply_search(&mut self, data: &Value) {
        let t = self.t();
        let mut rows = vec![self.search_card()];
        if let Some(sections) = data.get("sections").and_then(Value::as_array) {
            for section in sections {
                let provider = s(section, "provider");
                let title = s(section, "title");
                let header = if title.is_empty() || title == provider {
                    provider
                } else {
                    format!("{} • {}", provider, title)
                };
                if let Some(items) = section.get("items").and_then(Value::as_array) {
                    for (index, item) in items.iter().enumerate() {
                        let mut row = self.item_row(item);
                        if index == 0 {
                            row.header = header.clone();
                        }
                        rows.push(row);
                    }
                }
            }
        }
        if rows.len() == 1 {
            rows.push(Row::info(t.empty, ""));
        }
        self.search_rows = rows.clone();
        self.set_rows(rows);
        self.ui.set_loading(false);
    }

    fn apply_details(&mut self, data: &Value, provider: String, url: String, title: String) {
        let t = self.t();
        let item = data.get("item").unwrap_or(&Value::Null);
        let name = {
            let name = s(item, "title");
            if name.is_empty() { title } else { name }
        };
        self.ui.set_heading(name.clone().into());
        self.ui.set_subtitle(provider.clone().into());

        let is_series = data.get("isSeries").and_then(Value::as_bool).unwrap_or(false);
        let episodes = data.get("episodes").and_then(Value::as_array);
        let direct = data.get("directData").and_then(Value::as_str).unwrap_or("");
        let mut rows = Vec::new();

        if is_series {
            if let Some(first) = episodes.and_then(|eps| eps.first()) {
                rows.push(Row {
                    title: t.play.to_string(),
                    subtitle: self.episode_label(first),
                    kind: "action",
                    badge: String::new(),
                    active: false,
                    progress: 0.0,
                    header: String::new(),
                    action: Action::Play {
                        provider: provider.clone(),
                        url: url.clone(),
                        episode: 0,
                    },
                });
            }
        } else if !direct.is_empty() {
            rows.push(Row::action(
                t.play,
                &name,
                Action::Play {
                    provider: provider.clone(),
                    url: url.clone(),
                    episode: -1,
                },
            ));
        }

        let favorite = item.get("favorite").and_then(Value::as_bool).unwrap_or(false);
        rows.push(Row {
            title: if favorite {
                t.favorite_remove.to_string()
            } else {
                t.favorite_add.to_string()
            },
            subtitle: String::new(),
            kind: "action",
            badge: if favorite { "✓".into() } else { String::new() },
            active: favorite,
            progress: 0.0,
            header: String::new(),
            action: Action::ToggleFavorite {
                provider: provider.clone(),
                url: url.clone(),
                title: name.clone(),
            },
        });

        let mut info = Vec::new();
        if let Some(year) = opt_i(item, "year") {
            info.push(year.to_string());
        }
        let kind = s(item, "type");
        let label = type_label(&kind, t);
        if !label.is_empty() {
            info.push(label.to_string());
        }
        if let Some(score) = item.get("score").and_then(Value::as_f64) {
            if score > 0.0 {
                info.push(format!("{:.1}", score));
            }
        }
        let plot = s(item, "plot");
        let info_line = if info.is_empty() {
            t.no_plot.to_string()
        } else {
            info.join(" • ")
        };
        let info_text = if plot.is_empty() {
            info_line
        } else {
            format!("{}\n{}", info_line, trim_text(&plot, 260))
        };
        rows.push(Row::info(&name, &info_text));

        if let Some(episodes) = episodes {
            for (index, episode) in episodes.iter().enumerate() {
                let number = opt_i(episode, "number").unwrap_or((index + 1) as i64);
                let season = opt_i(episode, "season");
                let badge = match season {
                    Some(season) => format!("S{}E{}", season, number),
                    None => format!("#{}", number),
                };
                rows.push(Row {
                    title: format!("{} {}", t.episode, number),
                    subtitle: s(episode, "name"),
                    kind: "episode",
                    badge,
                    active: false,
                    progress: 0.0,
                    header: String::new(),
                    action: Action::Play {
                        provider: provider.clone(),
                        url: url.clone(),
                        episode: index as i64,
                    },
                });
            }
        }

        if let Some(recommendations) = data.get("recommendations").and_then(Value::as_array) {
            for (index, item) in recommendations.iter().enumerate() {
                let mut row = self.item_row(item);
                if index == 0 {
                    row.header = t.recommendations.to_string();
                }
                rows.push(row);
            }
        }

        self.set_rows(rows);
        self.ui.set_loading(false);
    }

    fn episode_label(&self, episode: &Value) -> String {
        let t = self.t();
        let number = opt_i(episode, "number").unwrap_or(0);
        let season = opt_i(episode, "season");
        let name = s(episode, "name");
        let base = match season {
            Some(season) => format!("S{} E{}", season, number),
            None => format!("{} {}", t.episode, number),
        };
        if name.is_empty() {
            base
        } else {
            format!("{} • {}", base, name)
        }
    }

    fn apply_favorites(&mut self, data: &Value) {
        let t = self.t();
        let mut rows = Vec::new();
        if let Some(items) = data.get("items").and_then(Value::as_array) {
            for item in items {
                rows.push(self.item_row(item));
            }
        }
        if rows.is_empty() {
            rows.push(Row::info(t.empty, t.search_placeholder));
        }
        self.set_rows(rows);
        self.ui.set_loading(false);
    }

    fn apply_history(&mut self, data: &Value) {
        let t = self.t();
        let mut rows = Vec::new();
        if let Some(entries) = data.get("entries").and_then(Value::as_array) {
            for value in entries {
                let entry = HistoryEntry {
                    provider: s(value, "provider"),
                    url: s(value, "url"),
                    title: s(value, "title"),
                    poster_url: s(value, "posterUrl"),
                    type_: s(value, "type"),
                    season: opt_i(value, "season"),
                    episode: opt_i(value, "episode"),
                    episode_title: s(value, "episodeTitle"),
                    data: s(value, "data"),
                    subtitle: s(value, "subtitle"),
                    resume_key: s(value, "resumeKey"),
                };
                let position = value.get("positionMs").and_then(Value::as_f64).unwrap_or(0.0);
                let duration = value.get("durationMs").and_then(Value::as_f64).unwrap_or(0.0);
                let completed = value
                    .get("completed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let progress = if duration > 0.0 && !completed {
                    (position / duration) as f32
                } else {
                    0.0
                };
                let badge = match (entry.season, entry.episode) {
                    (Some(season), Some(episode)) => format!("S{}E{}", season, episode),
                    _ => badge_for(&entry.type_).to_string(),
                };
                let mut subtitle = entry.episode_title.clone();
                if subtitle.is_empty() {
                    subtitle = entry.subtitle.clone();
                }
                if progress > 0.0 {
                    let percent = format!("{:.0}%", progress * 100.0);
                    subtitle = if subtitle.is_empty() {
                        percent
                    } else {
                        format!("{} • {}", subtitle, percent)
                    };
                }
                rows.push(Row {
                    title: entry.title.clone(),
                    subtitle,
                    kind: "item",
                    badge,
                    active: completed,
                    progress,
                    header: String::new(),
                    action: Action::Resume(entry),
                });
            }
        }
        if rows.is_empty() {
            rows.push(Row::info(t.empty, t.search_placeholder));
        }
        self.set_rows(rows);
        self.ui.set_loading(false);
    }

    fn apply_sources(&mut self, data: &Value) {
        let t = self.t();
        let mut rows = vec![
            Row {
                title: t.add_repository.to_string(),
                subtitle: t.add_repo_hint.to_string(),
                kind: "add-repo",
                badge: String::new(),
                active: false,
                progress: 0.0,
                header: String::new(),
                action: Action::None,
            },
            Row::action(t.update_all, "", Action::UpdateAll),
            Row::action(t.reload, "", Action::ReloadExtensions),
        ];

        let repositories = data
            .get("repositories")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if repositories.is_empty() {
            rows.push(Row::info(t.no_repositories, t.add_repo_hint));
        } else {
            for (index, repo) in repositories.iter().enumerate() {
                let name = s(repo, "name");
                let url = s(repo, "url");
                rows.push(Row {
                    title: name.clone(),
                    subtitle: url.clone(),
                    kind: "action",
                    badge: "REPO".into(),
                    active: false,
                    progress: 0.0,
                    header: if index == 0 {
                        t.repositories.to_string()
                    } else {
                        String::new()
                    },
                    action: Action::Repo { url, name },
                });
            }
        }

        if let Some(plugins) = data.get("plugins").and_then(Value::as_array) {
            if !plugins.is_empty() {
                for (index, plugin) in plugins.iter().enumerate() {
                    let name = s(plugin, "name");
                    let version = opt_i(plugin, "version").unwrap_or(0);
                    rows.push(Row {
                        title: name,
                        subtitle: format!("v{} • {}", version, s(plugin, "internalName")),
                        kind: "info",
                        badge: String::new(),
                        active: false,
                        progress: 0.0,
                        header: if index == 0 {
                            t.installed_extensions.to_string()
                        } else {
                            String::new()
                        },
                        action: Action::None,
                    });
                }
            }
        }

        self.set_rows(rows);
        self.ui.set_loading(false);
    }

    fn apply_repo(&mut self, data: &Value, url: String, name: String) {
        let t = self.t();
        self.ui.set_heading(name.into());
        let mut rows = Vec::new();
        if let Some(plugins) = data.get("plugins").and_then(Value::as_array) {
            for plugin in plugins {
                let installed = plugin
                    .get("installed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let version = opt_i(plugin, "version").unwrap_or(0);
                let language = s(plugin, "language");
                let description = s(plugin, "description");
                let mut subtitle = format!("v{}", version);
                if !language.is_empty() {
                    subtitle.push_str(" • ");
                    subtitle.push_str(&language);
                }
                if !description.is_empty() {
                    subtitle.push_str(" • ");
                    subtitle.push_str(&trim_text(&description, 90));
                }
                if installed {
                    subtitle = format!("{} • {}", t.installed, subtitle);
                }
                rows.push(Row {
                    title: s(plugin, "name"),
                    subtitle,
                    kind: "action",
                    badge: format!("v{}", version),
                    active: installed,
                    progress: 0.0,
                    header: String::new(),
                    action: Action::Install {
                        repo: url.clone(),
                        internal: s(plugin, "internalName"),
                    },
                });
            }
        }
        if rows.is_empty() {
            rows.push(Row::info(t.no_plugins, ""));
        }
        rows.push(Row::action(
            t.remove,
            t.remove_repo_hint,
            Action::RemoveRepo { url },
        ));
        self.set_rows(rows);
        self.ui.set_loading(false);
    }
}
