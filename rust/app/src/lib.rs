mod bridge;
mod i18n;
mod ui;

slint::include_modules!();

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    let settings_path = app.internal_data_path().map(|p| p.join("settings.json"));
    let lang = settings_path
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| {
            value
                .get("lang")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        })
        .map(|code| i18n::Lang::from_code(&code))
        .unwrap_or(i18n::Lang::Ar);

    let bridge = match bridge::Bridge::new(&app) {
        Ok(bridge) => std::sync::Arc::new(bridge),
        Err(error) => {
            eprintln!("C3 TV: cannot reach the Kotlin bridge: {error}");
            return;
        }
    };

    slint::android::init(app).unwrap();
    let window = AppWindow::new().unwrap();
    ui::run(window, bridge, lang, settings_path);
}
