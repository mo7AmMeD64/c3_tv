# C3 TV

Android TV front-end for the CloudStream 3 engine, written in Rust + Slint.

Based on [KodaStream / cloud3](https://github.com/mo7AmMeD64/c3_tv) which is a
fork of CloudStream 3. The CloudStream engine, extension loader and Media3
player are kept as-is, so existing `.cs3` extensions keep working.

## What it is

- TV-only UI (D-pad, 10-foot layout), Arabic first, English toggle.
- Home shelves, search across all installed providers, details, episodes,
  favorites, watch history and the original Media3 player.
- Extension management: add/remove repositories, install, update all, reload.
- No manga section and no episode downloads in the TV UI.

## Build

CI builds the APK on every push to `main` (`.github/workflows/build.yml`) and
uploads `c3tv-debug-apk` as a workflow artifact.

Local build:

```bash
# 1. Rust UI -> jniLibs (needs NDK 30.0.16248370)
cd rust/app
cargo ndk -t arm64-v8a -o ../../android/app/src/main/jniLibs build --release

# 2. APK
cd ../../android
./gradlew :app:assembleDebug
```

The APK is `arm64-v8a` only. Skia (used by Slint) publishes a prebuilt for
arm64; 32-bit devices would need a from-source Skia build.

## Layout

- `rust/app/` — Slint UI, JNI bridge, settings/i18n. Entry point `android_main`.
- `android/` — the CloudStream/KodaStream Android project (engine, player,
  extension loader) plus `TvActivity` and the `Bridge` JNI class.
- `android/library/`, `android/mihon-compat/` — unchanged upstream modules.

## License

GPL-3.0. See `android/LICENSE` and `android/NOTICE` for the full attribution of
CloudStream, KodaStream, Koda, Nuvio and the other projects this is built on.
