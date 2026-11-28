mod bridge;
mod i18n;
mod ui;

use std::panic::AssertUnwindSafe;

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

    let shell = bridge.clone();
    let result = std::panic::catch_unwind(AssertUnwindSafe(move || -> Result<(), String> {
        slint::android::init(app).map_err(|error| format!("platform init: {error}"))?;
        let window = AppWindow::new().map_err(|error| format!("window: {error}"))?;
        ui::run(window, shell, lang, settings_path).map_err(|error| format!("ui: {error}"))
    }));

    match result {
        Ok(Ok(())) => eprintln!("C3 TV: the TV shell closed"),
        Ok(Err(error)) => eprintln!("C3 TV: {error}"),
        Err(_) => eprintln!("C3 TV: the TV shell panicked"),
    }

    // The TV shell is optional: hand over to the Compose app instead of letting
    // the activity finish, which looks like the app exiting immediately.
    bridge.launch_main();
}
