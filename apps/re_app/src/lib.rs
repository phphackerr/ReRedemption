#![allow(dead_code)]

use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{self, BufRead};
use std::path::PathBuf;
use std::sync::{
    Arc,
    mpsc::{self, Receiver, TryRecvError},
};
use std::thread;
use std::time::{Duration, Instant};
use tracing::info;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{
    ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const DEFAULT_INTERACTION_RADIUS: f32 = 128.0;
const CLICK_INTERACTION_RADIUS: f32 = 150.0;
const CLICK_ACTOR_RADIUS: f32 = 96.0;
const RIGHT_CLICK_DRAG_THRESHOLD_PX: f64 = 4.0;
#[cfg(test)]
const SCREEN_ACTOR_PICK_OFFSETS: [[f32; 3]; 17] = [
    [0.0, 0.0, 16.0],
    [0.0, 0.0, 48.0],
    [0.0, 0.0, 80.0],
    [0.0, 0.0, 112.0],
    [0.0, 0.0, 144.0],
    [28.0, 0.0, 48.0],
    [-28.0, 0.0, 48.0],
    [0.0, 28.0, 48.0],
    [0.0, -28.0, 48.0],
    [28.0, 0.0, 88.0],
    [-28.0, 0.0, 88.0],
    [0.0, 28.0, 88.0],
    [0.0, -28.0, 88.0],
    [24.0, 24.0, 72.0],
    [-24.0, 24.0, 72.0],
    [24.0, -24.0, 72.0],
    [-24.0, -24.0, 72.0],
];
const MAX_WINDOW_STATIC_SCENE_CACHE_ENTRIES: usize = 10;
const WINDOW_STATIC_SCENE_PRELOAD_DELAY: Duration = Duration::from_millis(750);
const WINDOW_STATIC_SCENE_PRELOAD_SPACING: Duration = Duration::from_millis(250);
const WINDOW_PLAYER_VISUAL_THING_INDEX: usize = 9_999_000;
const WINDOW_PLAYER_VISUAL_MODEL: &str = "christof";
const WINDOW_PLAYER_VISUAL_MOTION_SET: &str = "Christof";

use re_audio::*;
use re_game::sim::*;

use re_input::*;

mod app;
use app::*;
#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
use android::*;
#[cfg(target_os = "android")]
mod android_pad;
mod args;
mod launcher;
use args::*;
mod presenter;
use presenter::*;
mod shell;
use shell::*;
mod tools;
use tools::*;

pub use tools::run;

#[cfg(test)]
mod tests;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    configure_android_fullscreen(&app);
    let end = AndroidEnd::of(&app);
    let run = || {
        let args = android_intent_string_extra(&app, "com.reredemption.EXTRA_ARGUMENTS");
        let args = args.unwrap_or_default();
        let args = tools::parse(args.split_whitespace().map(str::to_owned))?;
        let args = Args {
            game_data: android_game_data_path(&app),
            window: true,
            ..args
        };
        run_window_shell_android(&args, app.clone())
    };

    match run() {
        Ok(()) => end.clear(),
        Err(error) => {
            eprintln!("android window failed: {error:#}");
            end.tell(&format!("{error:#}"));
        }
    }
}
