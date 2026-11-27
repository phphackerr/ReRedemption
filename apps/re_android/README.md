# Android launcher scaffold

This is a Gradle/Kotlin launcher shell for the Rust game.

The current production Android path still works through `cargo apk`. This project is intentionally separate so the launcher can evolve without breaking the fast native test loop.

## How it starts Rust

Android does not start `re_app.exe`. The Rust crate is built as `libre_app.so` for `arm64-v8a`.

`LauncherActivity` is normal Kotlin UI built with Jetpack Compose and Material 3. When the user presses launch, it starts `RustGameActivity`:

```kotlin
startActivity(Intent(this, RustGameActivity::class.java).apply {
    putExtra("com.reredemption.EXTRA_GAME_DATA_PATH", gameData.absolutePath)
})
```

`RustGameActivity` subclasses `android.app.NativeActivity`. The manifest points NativeActivity at the Rust library:

```xml
<meta-data android:name="android.app.lib_name" android:value="re_app" />
```

NativeActivity loads `libre_app.so`; the `android-activity` glue inside `winit` calls Rust `android_main(app)`.

## Build

From this directory:

```powershell
gradle :app:assembleDebug
```

The Gradle task runs cargo under the NDK environment:

```powershell
cargo apk -- build -p re_app --release --target aarch64-linux-android --target-dir target-android-launcher
```

and copies `target-android-launcher/aarch64-linux-android/release/libre_app.so` into generated `jniLibs`.

## Required local tools

Install:

- Android Studio, or Android SDK command line tools.
- Android SDK Platform 35.
- Android SDK Build Tools 35.
- Android Platform Tools, for `adb`.
- Android NDK.
- Java 17 or newer.
- Rust target: `rustup target add aarch64-linux-android`.
- `cargo-apk`: `cargo install cargo-apk`.

Recommended environment on Windows:

```powershell
$env:ANDROID_HOME="$env:LOCALAPPDATA\Android\Sdk"
$env:ANDROID_SDK_ROOT=$env:ANDROID_HOME
$env:PATH="$env:ANDROID_HOME\platform-tools;$env:ANDROID_HOME\cmdline-tools\latest\bin;$env:ANDROID_HOME\emulator;$env:PATH"
```

For this machine right now, `java` and `cargo-apk` are visible, but `adb`, `gradle`, `sdkmanager`, `ANDROID_HOME`, and `ANDROID_SDK_ROOT` are not visible on PATH.

## Game files

The launcher currently expects:

```text
/sdcard/Android/data/com.reredemption.app/files/game
```

The Rust side also reads the `com.reredemption.EXTRA_GAME_DATA_PATH` intent extra and falls back to app external/internal `game` folders.
