# Android launcher

The launcher finds the game's files, changes its settings and starts it. It is made with Kotlin and
Jetpack Compose. The game itself is `re_app` built as a library, which also reads and writes the
settings for the launcher.

## Build

```powershell
cd apps\re_android
.\gradlew :app:assembleRelease
```

The package is `app/build/outputs/apk/release/app-release.apk`, for 64-bit ARM phones with Android 8
or newer. Gradle builds the Rust library by itself. It needs:

- Java 17 or newer
- Android SDK Platform 35 and NDK 29.0.14206865, with `ANDROID_HOME` set
- `rustup target add aarch64-linux-android`
- `cargo install cargo-ndk`

Without a key of your own the package is signed with the debug key of your computer. To sign with
your own, write `keystore.properties` in this folder. Git ignores it.

```properties
storeFile=release.jks
storePassword=...
keyAlias=...
keyPassword=...
```

An update only installs over a package signed with the same key, so keep it and its password safe.

GitHub signs the releases with a key called `reredemption` in a keystore with one password. The
repository keeps both as secrets: `ANDROID_KEYSTORE`, the file in Base64, and
`ANDROID_KEYSTORE_PASSWORD`.

## Game files

Copy the folder of the PC game anywhere on the phone or its card, for example to `Games/Redemption`.
The launcher asks to see all files, looks for the game by itself, and has a list of folders to choose
from by hand. Settings and saves are kept in the game's folder, as on the PC, so they stay when the
app is removed.

Without that permission the launcher only looks in its own folder,
`Android/data/com.reredemption.app/files`.

## Starting in a scene

A debug build (`.\gradlew :app:assembleDebug`) can be started from a computer, past the launcher and
with the same arguments as on the PC:

```powershell
adb shell "am start -n com.reredemption.app/com.reredemption.launcher.GameActivity --es com.reredemption.EXTRA_GAME_DATA_PATH /sdcard/Games/Redemption --es com.reredemption.EXTRA_ARGUMENTS '--no-video --window-location OldTown --window-chronicle prague.nsc'"
adb logcat -s RustStdoutStderr
```

## How it works

- `LauncherActivity` and `ui/` are what is seen; `LauncherModel` is what the launcher knows.
- `Engine` calls the library: `apps/re_app/src/launcher/phone.rs`.
- `GameActivity` is the game. It has a process of its own, because the library can start only once in
  one. The process ends with the game, and the launcher is there again.
- If the game ends with an error, it leaves the reason in a file, and the launcher shows it.
