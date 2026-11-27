use crate::AppWindow;
use slint::ComponentHandle;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ar,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ar => "ar",
            Lang::En => "en",
        }
    }

    pub fn from_code(code: &str) -> Self {
        if code.eq_ignore_ascii_case("en") {
            Lang::En
        } else {
            Lang::Ar
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Lang::Ar => Lang::En,
            Lang::En => Lang::Ar,
        }
    }
}

pub struct Txt {
    pub nav_home: &'static str,
    pub nav_search: &'static str,
    pub nav_library: &'static str,
    pub nav_history: &'static str,
    pub nav_sources: &'static str,
    pub nav_settings: &'static str,
    pub home_title: &'static str,
    pub search_title: &'static str,
    pub library_title: &'static str,
    pub history_title: &'static str,
    pub sources_title: &'static str,
    pub settings_title: &'static str,
    pub details_title: &'static str,
    pub loading: &'static str,
    pub empty: &'static str,
    pub no_providers: &'static str,
    pub open_sources: &'static str,
    pub play: &'static str,
    pub resume: &'static str,
    pub favorite_add: &'static str,
    pub favorite_remove: &'static str,
    pub season: &'static str,
    pub episode: &'static str,
    pub source: &'static str,
    pub change_source: &'static str,
    pub add_repository: &'static str,
    pub update_all: &'static str,
    pub installed: &'static str,
    pub install: &'static str,
    pub uninstall: &'static str,
    pub remove: &'static str,
    pub language: &'static str,
    pub language_value: &'static str,
    pub about: &'static str,
    pub about_text: &'static str,
    pub reload: &'static str,
    pub search_placeholder: &'static str,
    pub search_hint: &'static str,
    pub add_repo_title: &'static str,
    pub add_repo_hint: &'static str,
    pub cancel: &'static str,
    pub results: &'static str,
    pub recommendations: &'static str,
    pub repositories: &'static str,
    pub installed_extensions: &'static str,
    pub no_plugins: &'static str,
    pub version: &'static str,
    pub press_ok: &'static str,
    pub error_prefix: &'static str,
    pub done: &'static str,
    pub no_repositories: &'static str,
    pub search_again: &'static str,
    pub remove_repo_hint: &'static str,
    pub movie: &'static str,
    pub series: &'static str,
    pub anime: &'static str,
    pub no_plot: &'static str,
}

pub fn strings(lang: Lang) -> &'static Txt {
    match lang {
        Lang::Ar => &AR,
        Lang::En => &EN,
    }
}

pub fn apply(ui: &AppWindow, lang: Lang) {
    let t = strings(lang);
    let g = ui.global::<crate::Strings>();
    g.set_nav_home(t.nav_home.into());
    g.set_nav_search(t.nav_search.into());
    g.set_nav_library(t.nav_library.into());
    g.set_nav_history(t.nav_history.into());
    g.set_nav_sources(t.nav_sources.into());
    g.set_nav_settings(t.nav_settings.into());
    g.set_home_title(t.home_title.into());
    g.set_search_title(t.search_title.into());
    g.set_library_title(t.library_title.into());
    g.set_history_title(t.history_title.into());
    g.set_sources_title(t.sources_title.into());
    g.set_settings_title(t.settings_title.into());
    g.set_details_title(t.details_title.into());
    g.set_loading(t.loading.into());
    g.set_empty(t.empty.into());
    g.set_no_providers(t.no_providers.into());
    g.set_open_sources(t.open_sources.into());
    g.set_play(t.play.into());
    g.set_resume(t.resume.into());
    g.set_favorite_add(t.favorite_add.into());
    g.set_favorite_remove(t.favorite_remove.into());
    g.set_season(t.season.into());
    g.set_episode(t.episode.into());
    g.set_source(t.source.into());
    g.set_change_source(t.change_source.into());
    g.set_add_repository(t.add_repository.into());
    g.set_update_all(t.update_all.into());
    g.set_installed(t.installed.into());
    g.set_install(t.install.into());
    g.set_uninstall(t.uninstall.into());
    g.set_remove(t.remove.into());
    g.set_language(t.language.into());
    g.set_language_value(t.language_value.into());
    g.set_about(t.about.into());
    g.set_about_text(t.about_text.into());
    g.set_reload(t.reload.into());
    g.set_search_placeholder(t.search_placeholder.into());
    g.set_search_hint(t.search_hint.into());
    g.set_add_repo_title(t.add_repo_title.into());
    g.set_add_repo_hint(t.add_repo_hint.into());
    g.set_cancel(t.cancel.into());
    g.set_results(t.results.into());
    g.set_recommendations(t.recommendations.into());
    g.set_repositories(t.repositories.into());
    g.set_installed_extensions(t.installed_extensions.into());
    g.set_no_plugins(t.no_plugins.into());
    g.set_version(t.version.into());
    g.set_press_ok(t.press_ok.into());
    ui.set_rtl(lang == Lang::Ar);
}

static AR: Txt = Txt {
    nav_home: "الرئيسية",
    nav_search: "بحث",
    nav_library: "المكتبة",
    nav_history: "السجل",
    nav_sources: "المصادر",
    nav_settings: "الإعدادات",
    home_title: "الرئيسية",
    search_title: "بحث",
    library_title: "المكتبة",
    history_title: "السجل",
    sources_title: "المصادر",
    settings_title: "الإعدادات",
    details_title: "التفاصيل",
    loading: "جارٍ التحميل…",
    empty: "لا يوجد شيء هنا بعد",
    no_providers: "لا توجد إضافات مثبّتة",
    open_sources: "افتح المصادر",
    play: "تشغيل",
    resume: "متابعة",
    favorite_add: "أضف إلى المفضلة",
    favorite_remove: "أزل من المفضلة",
    season: "الموسم",
    episode: "الحلقة",
    source: "المصدر",
    change_source: "اضغط موافق للتغيير",
    add_repository: "أضف مستودعًا",
    update_all: "حدّث كل الإضافات",
    installed: "مثبّت",
    install: "تثبيت",
    uninstall: "إزالة",
    remove: "احذف المستودع",
    language: "اللغة",
    language_value: "العربية",
    about: "حول",
    about_text: "C3 TV 1.0.0 — رخصة GPL-3.0. مبني على CloudStream 3 / KodaStream. الإضافات برامج طرف ثالث.",
    reload: "أعد تحميل الإضافات",
    search_placeholder: "اكتب عنوانًا…",
    search_hint: "اضغط موافق للبحث، ورجوع للإلغاء",
    add_repo_title: "أضف مستودعًا",
    add_repo_hint: "الصق رابط repo.json ثم اضغط موافق",
    cancel: "إلغاء",
    results: "النتائج",
    recommendations: "أعمال مشابهة",
    repositories: "المستودعات",
    installed_extensions: "الإضافات المثبّتة",
    no_plugins: "لا توجد إضافات في هذا المستودع",
    version: "الإصدار",
    press_ok: "اضغط موافق",
    error_prefix: "خطأ",
    done: "تم",
    no_repositories: "لا توجد مستودعات بعد",
    search_again: "ابحث مرة أخرى",
    remove_repo_hint: "سيُحذف المستودع وكل إضافاته",
    movie: "فيلم",
    series: "مسلسل",
    anime: "أنمي",
    no_plot: "لا يوجد وصف",
};

static EN: Txt = Txt {
    nav_home: "Home",
    nav_search: "Search",
    nav_library: "Library",
    nav_history: "History",
    nav_sources: "Sources",
    nav_settings: "Settings",
    home_title: "Home",
    search_title: "Search",
    library_title: "Library",
    history_title: "History",
    sources_title: "Sources",
    settings_title: "Settings",
    details_title: "Details",
    loading: "Loading…",
    empty: "Nothing here yet",
    no_providers: "No extensions installed",
    open_sources: "Open Sources",
    play: "Play",
    resume: "Resume",
    favorite_add: "Add to favorites",
    favorite_remove: "Remove from favorites",
    season: "Season",
    episode: "Episode",
    source: "Source",
    change_source: "Press OK to change",
    add_repository: "Add repository",
    update_all: "Update all extensions",
    installed: "Installed",
    install: "Install",
    uninstall: "Uninstall",
    remove: "Remove repository",
    language: "Language",
    language_value: "English",
    about: "About",
    about_text: "C3 TV 1.0.0 — GPL-3.0. Based on CloudStream 3 / KodaStream. Extensions are third-party code.",
    reload: "Reload extensions",
    search_placeholder: "Type a title…",
    search_hint: "Press OK to search, Back to cancel",
    add_repo_title: "Add repository",
    add_repo_hint: "Paste the repo.json URL, then press OK",
    cancel: "Cancel",
    results: "Results",
    recommendations: "More like this",
    repositories: "Repositories",
    installed_extensions: "Installed extensions",
    no_plugins: "No extensions in this repository",
    version: "Version",
    press_ok: "Press OK",
    error_prefix: "Error",
    done: "Done",
    no_repositories: "No repositories yet",
    search_again: "Search again",
    remove_repo_hint: "Removes the repository and all its extensions",
    movie: "Movie",
    series: "Series",
    anime: "Anime",
    no_plot: "No description",
};
