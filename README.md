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

CI builds two APKs on every push to `main` (`.github/workflows/build.yml`) and
uploads `c3tv-apks`:

- `c3tv-armv7-debug.apk` — 32-bit ARM, no Rust library. Use this on 32-bit
  (armeabi-v7a) TVs; it runs the original Compose UI.
- `c3tv-arm64-debug.apk` — 64-bit ARM with the Rust/Slint TV UI, falling back
  to the Compose UI when the native shell cannot start. Phones use the Compose
  UI through the launcher icon.

Local build:

```bash
# 1. armv7 APK (no native Rust library)
cd android
./gradlew :app:assembleDebug -Pc3tv.abi=armeabi-v7a

# 2. Rust UI -> jniLibs (needs NDK 30.0.16248370)
cd ../rust/app
cargo ndk -t arm64-v8a -o ../../android/app/src/main/jniLibs build --release

# 3. arm64 APK with the TV UI
cd ../../android
./gradlew :app:assembleDebug
```

Skia (used by Slint) publishes a prebuilt for arm64 only, so the Rust UI is
64-bit ARM only. The armv7 APK exists for 32-bit devices.

## Layout

- `rust/app/` — Slint UI, JNI bridge, settings/i18n. Entry point `android_main`.
- `android/` — the CloudStream/KodaStream Android project (engine, player,
  extension loader) plus `TvActivity`, the `LauncherActivity` router and the
  `Bridge` JNI class.
- `android/library/`, `android/mihon-compat/` — unchanged upstream modules.

## License

GPL-3.0. See `android/LICENSE` and `android/NOTICE` for the full attribution of
CloudStream, KodaStream, Koda, Nuvio and the other projects this is built on.
