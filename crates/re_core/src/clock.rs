//! The game clock: the time the world runs on.
//!
//! The world reads its time once per frame. The clock stands still while the game is paused
//! and otherwise moves on by the frame's length, kept between 1 ms and 1 s, so a long stall
//! does not fast-forward the world. Until the first frame ticks it, it follows real time.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The shortest step the clock takes in a frame.
pub const MIN_STEP: Duration = Duration::from_millis(1);
/// The longest step the clock takes in a frame.
pub const MAX_STEP: Duration = Duration::from_millis(1000);

#[derive(Debug, Clone, Default)]
pub struct GameClock {
    origin: Option<Instant>,
    elapsed: Duration,
    last_tick: Option<Instant>,
    paused: bool,
    scale: Option<f32>,
}

impl GameClock {
    pub const fn new() -> Self {
        Self {
            origin: None,
            elapsed: Duration::ZERO,
            last_tick: None,
            paused: false,
            scale: None,
        }
    }

    /// The world's time this frame.
    pub fn now(&self) -> Instant {
        match self.origin {
            Some(origin) => origin + self.elapsed,
            None => Instant::now(),
        }
    }

    /// Starts a frame at real time `real_now` and returns how far the world moves on in it.
    pub fn tick(&mut self, real_now: Instant) -> Duration {
        let Some(last_tick) = self.last_tick.replace(real_now) else {
            self.origin = Some(real_now);
            self.elapsed = Duration::ZERO;
            return Duration::ZERO;
        };
        if self.paused {
            return Duration::ZERO;
        }
        let step = real_now
            .saturating_duration_since(last_tick)
            .clamp(MIN_STEP, MAX_STEP);
        let step = step.mul_f32(self.scale.unwrap_or(1.)).min(MAX_STEP);
        self.elapsed += step;
        step
    }

    /// Pauses or resumes the world. Returns whether that changed anything.
    pub fn set_paused(&mut self, paused: bool) -> bool {
        let changed = self.paused != paused;
        self.paused = paused;
        changed
    }

    pub fn paused(&self) -> bool {
        self.paused
    }
}

static CLOCK: Mutex<GameClock> = Mutex::new(GameClock::new());

fn with_clock<T>(f: impl FnOnce(&mut GameClock) -> T) -> T {
    let mut clock = CLOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f(&mut clock)
}

/// The world's time this frame.
pub fn now() -> Instant {
    with_clock(|clock| clock.now())
}

/// Starts a frame; see [`GameClock::tick`].
pub fn tick(real_now: Instant) -> Duration {
    with_clock(|clock| clock.tick(real_now))
}

/// Pauses or resumes the world; see [`GameClock::set_paused`].
pub fn set_paused(paused: bool) -> bool {
    with_clock(|clock| clock.set_paused(paused))
}

pub fn set_time_scale(scale: f32) {
    if scale.is_finite() && (0.0..=20.).contains(&scale) {
        with_clock(|clock| clock.scale = Some(scale));
    }
}
pub fn time_scale() -> f32 {
    with_clock(|clock| clock.scale.unwrap_or(1.))
}
pub fn is_paused() -> bool {
    with_clock(|clock| clock.paused())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_follows_real_time_until_the_first_frame() {
        let clock = GameClock::new();
        let before = Instant::now();
        assert!(clock.now() >= before);
    }

    #[test]
    fn clock_holds_its_time_within_a_frame_and_moves_by_the_frame() {
        let start = Instant::now();
        let mut clock = GameClock::new();
        assert_eq!(clock.tick(start), Duration::ZERO);
        assert_eq!(clock.now(), start);
        assert_eq!(clock.now(), start);

        let step = clock.tick(start + Duration::from_millis(16));
        assert_eq!(step, Duration::from_millis(16));
        assert_eq!(clock.now(), start + Duration::from_millis(16));
    }

    #[test]
    fn clock_stands_still_while_paused() {
        let start = Instant::now();
        let mut clock = GameClock::new();
        clock.tick(start);
        clock.tick(start + Duration::from_millis(10));
        assert!(clock.set_paused(true));
        assert!(!clock.set_paused(true));
        assert_eq!(clock.tick(start + Duration::from_secs(30)), Duration::ZERO);
        assert_eq!(clock.now(), start + Duration::from_millis(10));

        assert!(clock.set_paused(false));
        assert_eq!(
            clock.tick(start + Duration::from_millis(30_020)),
            Duration::from_millis(20)
        );
        assert_eq!(clock.now(), start + Duration::from_millis(30));
    }

    #[test]
    fn clock_steps_at_least_a_millisecond_and_at_most_a_second() {
        let start = Instant::now();
        let mut clock = GameClock::new();
        clock.tick(start);
        assert_eq!(clock.tick(start), MIN_STEP);
        assert_eq!(clock.tick(start + Duration::from_secs(10)), MAX_STEP);
    }
}
