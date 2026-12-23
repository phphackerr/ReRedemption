//! Android entry glue: game folder location and immersive fullscreen.

use crate::*;

#[cfg(target_os = "android")]
#[allow(dead_code)]
pub(crate) fn run_window_shell_android(
    args: &Args,
    app: winit::platform::android::activity::AndroidApp,
) -> Result<()> {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    let mut builder = EventLoop::builder();
    builder.with_android_app(app.clone());
    let event_loop = builder.build()?;
    run_window_shell_with_event_loop(
        args,
        event_loop,
        WindowShellOptions {
            android_app: Some(app),
        },
    )
}

#[cfg(target_os = "android")]
#[allow(dead_code)]
pub(crate) fn android_game_data_path(
    app: &winit::platform::android::activity::AndroidApp,
) -> PathBuf {
    const EXTRA_GAME_DATA_PATH: &str = "com.reredemption.EXTRA_GAME_DATA_PATH";

    if let Some(path) = android_intent_string_extra(app, EXTRA_GAME_DATA_PATH) {
        let game_data = PathBuf::from(path);
        if game_data.join("Chronicles").join("Prague.nsc").is_file() {
            eprintln!("android_game_data intent={}", game_data.display());
            return game_data;
        }
        eprintln!("android_game_data intent_missing={}", game_data.display());
    }

    let candidates = [app.external_data_path(), app.internal_data_path()];
    for root in candidates.into_iter().flatten() {
        let game_data = root.join("game");
        if game_data.join("Chronicles").join("Prague.nsc").is_file() {
            eprintln!("android_game_data path={}", game_data.display());
            return game_data;
        }
    }

    let fallback = app
        .external_data_path()
        .or_else(|| app.internal_data_path())
        .unwrap_or_else(|| PathBuf::from("."))
        .join("game");
    eprintln!("android_game_data fallback={}", fallback.display());
    fallback
}

#[cfg(target_os = "android")]
pub(crate) fn android_intent_string_extra(
    app: &winit::platform::android::activity::AndroidApp,
    key: &str,
) -> Option<String> {
    use jni::{
        JValue,
        objects::{Global, JObject, JString},
    };

    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
        let raw_activity = app.activity_as_ptr() as jni::sys::jobject;
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw_activity)? };
        let intent = env
            .call_method(
                activity.as_ref(),
                jni::jni_str!("getIntent"),
                jni::jni_sig!("()Landroid/content/Intent;"),
                &[],
            )?
            .l()?;
        let key = env.new_string(key)?;
        let value = env
            .call_method(
                &intent,
                jni::jni_str!("getStringExtra"),
                jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&key)],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        let value = env.cast_local::<JString>(value)?;
        let value = value.try_to_string(env)?;
        Ok(Some(value))
    })
    .ok()
    .flatten()
}

/// Tells the launcher why the game ended, in a file the launcher looks for.
#[cfg(target_os = "android")]
pub(crate) struct AndroidEnd(Option<PathBuf>);

#[cfg(target_os = "android")]
impl AndroidEnd {
    /// From now on a panic is told of as well.
    pub(crate) fn of(app: &winit::platform::android::activity::AndroidApp) -> Self {
        let file = app
            .internal_data_path()
            .map(|folder| folder.join("game-error.txt"));
        let end = Self(file.clone());
        end.clear();
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            usual(panic);
            let words = panic.payload_as_str().unwrap_or("the game panicked");
            Self(file.clone()).tell(words);
        }));
        end
    }

    pub(crate) fn clear(&self) {
        if let Some(file) = &self.0 {
            let _ = std::fs::remove_file(file);
        }
    }

    pub(crate) fn tell(&self, why: &str) {
        if let Some(file) = &self.0
            && let Err(error) = std::fs::write(file, why)
        {
            eprintln!("why the game ended could not be written: {error}");
        }
    }
}

#[cfg(target_os = "android")]
#[allow(dead_code)]
pub(crate) fn configure_android_fullscreen(app: &winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::activity::WindowManagerFlags;

    app.set_window_flags(
        WindowManagerFlags::FULLSCREEN | WindowManagerFlags::KEEP_SCREEN_ON,
        WindowManagerFlags::FORCE_NOT_FULLSCREEN,
    );
    hide_android_system_bars(app);
}

#[cfg(target_os = "android")]
pub(crate) fn hide_android_system_bars(app: &winit::platform::android::activity::AndroidApp) {
    let runner = app.clone();
    let callback_app = app.clone();
    runner.run_on_java_main_thread(Box::new(move || {
        if let Err(error) = apply_android_immersive_flags(&callback_app) {
            eprintln!("android immersive mode failed: {error}");
        }
    }));
}

#[cfg(target_os = "android")]
pub(crate) fn apply_android_immersive_flags(
    app: &winit::platform::android::activity::AndroidApp,
) -> jni::errors::Result<()> {
    use jni::{
        JValue,
        objects::{Global, JObject},
    };

    const SYSTEM_UI_FLAG_LOW_PROFILE: i32 = 0x0000_0001;
    const SYSTEM_UI_FLAG_HIDE_NAVIGATION: i32 = 0x0000_0002;
    const SYSTEM_UI_FLAG_FULLSCREEN: i32 = 0x0000_0004;
    const SYSTEM_UI_FLAG_LAYOUT_STABLE: i32 = 0x0000_0100;
    const SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION: i32 = 0x0000_0200;
    const SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN: i32 = 0x0000_0400;
    const SYSTEM_UI_FLAG_IMMERSIVE_STICKY: i32 = 0x0000_1000;

    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        let raw_activity = app.activity_as_ptr() as jni::sys::jobject;
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw_activity)? };
        let window = env
            .call_method(
                activity.as_ref(),
                jni::jni_str!("getWindow"),
                jni::jni_sig!("()Landroid/view/Window;"),
                &[],
            )?
            .l()?;
        let decor_view = env
            .call_method(
                &window,
                jni::jni_str!("getDecorView"),
                jni::jni_sig!("()Landroid/view/View;"),
                &[],
            )?
            .l()?;
        let flags = SYSTEM_UI_FLAG_LOW_PROFILE
            | SYSTEM_UI_FLAG_HIDE_NAVIGATION
            | SYSTEM_UI_FLAG_FULLSCREEN
            | SYSTEM_UI_FLAG_LAYOUT_STABLE
            | SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
            | SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
            | SYSTEM_UI_FLAG_IMMERSIVE_STICKY;
        env.call_method(
            &decor_view,
            jni::jni_str!("setSystemUiVisibility"),
            jni::jni_sig!("(I)V"),
            &[JValue::Int(flags)],
        )?;
        Ok(())
    })
}

/// Finds what of the screen neither the keyboard nor the system's bars cover. It is told a
/// little later, by the thread that knows.
#[cfg(target_os = "android")]
pub(crate) fn find_free_screen(
    app: &winit::platform::android::activity::AndroidApp,
    found: std::sync::Arc<std::sync::Mutex<Option<[i32; 4]>>>,
) {
    let runner = app.clone();
    let app = app.clone();
    runner.run_on_java_main_thread(Box::new(move || match free_screen(&app) {
        Ok(free) => {
            if let Ok(mut found) = found.lock() {
                *found = Some(free);
            }
        }
        Err(error) => eprintln!("android free screen: {error}"),
    }));
}

#[cfg(target_os = "android")]
fn free_screen(
    app: &winit::platform::android::activity::AndroidApp,
) -> jni::errors::Result<[i32; 4]> {
    use jni::{
        JValue,
        objects::{Global, JObject},
    };

    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<[i32; 4]> {
        let raw_activity = app.activity_as_ptr() as jni::sys::jobject;
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw_activity)? };
        let window = env
            .call_method(
                activity.as_ref(),
                jni::jni_str!("getWindow"),
                jni::jni_sig!("()Landroid/view/Window;"),
                &[],
            )?
            .l()?;
        let decor_view = env
            .call_method(
                &window,
                jni::jni_str!("getDecorView"),
                jni::jni_sig!("()Landroid/view/View;"),
                &[],
            )?
            .l()?;
        let free = env.new_object(
            jni::jni_str!("android/graphics/Rect"),
            jni::jni_sig!("()V"),
            &[],
        )?;
        env.call_method(
            &decor_view,
            jni::jni_str!("getWindowVisibleDisplayFrame"),
            jni::jni_sig!("(Landroid/graphics/Rect;)V"),
            &[JValue::Object(&free)],
        )?;
        let mut sides = [0; 4];
        for (side, name) in sides.iter_mut().zip([
            jni::jni_str!("left"),
            jni::jni_str!("top"),
            jni::jni_str!("right"),
            jni::jni_str!("bottom"),
        ]) {
            *side = env.get_field(&free, name, jni::jni_sig!("I"))?.i()?;
        }
        Ok(sides)
    })
}
