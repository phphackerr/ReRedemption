//! The hovered thing's description boxes fading in and out.

use crate::*;

/// How long a description box takes to fade in, and again to fade out.
const ROLLOVER_FADE: Duration = Duration::from_millis(300);

/// How long the large description of something in the world or in the bar waits after the
/// small one.
const LARGE_ROLLOVER_WAIT: Duration = Duration::from_millis(1500);

/// A box that fades in while there is something to show in it and fades out, still showing
/// the last of it, once there is not.
#[derive(Debug, Clone, Default)]
pub(crate) struct FadingBox<T> {
    shown: Option<T>,
    opacity: f32,
}

impl<T> FadingBox<T> {
    /// Moves the fade on by `step` (the share of a whole fade this frame takes) towards
    /// showing `wanted`, or towards nothing.
    pub(crate) fn update(&mut self, wanted: Option<T>, step: f32) {
        match wanted {
            Some(value) => {
                self.shown = Some(value);
                self.opacity = (self.opacity + step).min(1.0);
            }
            None => {
                self.opacity = (self.opacity - step).max(0.0);
                if self.opacity <= 0.0 {
                    self.shown = None;
                }
            }
        }
    }

    /// What the box shows and how far it has faded out (0 fully shown, 1 gone).
    pub(crate) fn shown(&self) -> Option<(&T, f32)> {
        self.shown.as_ref().map(|value| (value, 1.0 - self.opacity))
    }
}

/// The small and the large description of what the pointer is over.
#[derive(Debug, Clone, Default)]
pub(crate) struct RolloverFade {
    small: FadingBox<(String, u32)>,
    large: FadingBox<Vec<String>>,
    updated_at: Option<Instant>,
    /// Since when the pointer has been over one thing or another.
    described_since: Option<Instant>,
}

impl RolloverFade {
    /// Fades the boxes towards showing `description` at `now`, the large one after a while if
    /// it `waits`.
    pub(crate) fn update(
        &mut self,
        description: Option<&WindowRolloverDescription>,
        waits: bool,
        now: Instant,
    ) {
        self.described_since = description.and(self.described_since.or(Some(now)));
        let large_due = !waits
            || self
                .described_since
                .is_some_and(|since| now.saturating_duration_since(since) >= LARGE_ROLLOVER_WAIT);
        let elapsed = self
            .updated_at
            .map_or(Duration::ZERO, |then| now.saturating_duration_since(then));
        self.updated_at = Some(now);
        let step = elapsed.as_secs_f32() / ROLLOVER_FADE.as_secs_f32();
        self.small.update(
            description.map(|description| (description.text.clone(), description.argb)),
            step,
        );
        self.large.update(
            description
                .filter(|description| {
                    let mut lines = description.large_lines.iter();
                    large_due && lines.any(|line| !line.trim().is_empty())
                })
                .map(|description| description.large_lines.clone()),
            step,
        );
    }

    pub(crate) fn small(&self) -> Option<(&(String, u32), f32)> {
        self.small.shown()
    }

    pub(crate) fn large(&self) -> Option<(&Vec<String>, f32)> {
        self.large.shown()
    }
}

#[cfg(test)]
#[test]
pub(crate) fn description_box_fades_in_and_out_over_three_tenths_of_a_second() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let description = WindowRolloverDescription {
        text: "Sword".to_owned(),
        argb: 0xffff_ffff,
        large_lines: Vec::new(),
    };
    let mut fade = RolloverFade::default();
    fade.update(Some(&description), false, at(0));
    assert_eq!(fade.small().map(|(_, faded)| faded), Some(1.0));
    fade.update(Some(&description), false, at(150));
    assert!((fade.small().expect("fading in").1 - 0.5).abs() < 0.001);
    fade.update(Some(&description), false, at(400));
    assert_eq!(fade.small().map(|(_, faded)| faded), Some(0.0));
    assert!(fade.large().is_none());

    // Once the pointer leaves, the last text stays while it fades out.
    fade.update(None, false, at(550));
    let (shown, faded) = fade.small().expect("fading out");
    assert_eq!(shown.0, "Sword");
    assert!((faded - 0.5).abs() < 0.001);
    fade.update(None, false, at(700));
    assert!(fade.small().is_none());
}

#[cfg(test)]
#[test]
pub(crate) fn large_box_stays_hidden_while_its_lines_are_blank() {
    let start = Instant::now();
    let mut fade = RolloverFade::default();
    let blank = WindowRolloverDescription {
        text: "Key".to_owned(),
        argb: 0xffff_ffff,
        large_lines: vec![String::new(), " ".to_owned()],
    };
    fade.update(Some(&blank), false, start);
    assert!(fade.small().is_some());
    assert!(fade.large().is_none());

    let described = WindowRolloverDescription {
        large_lines: vec![String::new(), "Opens a door".to_owned()],
        ..blank
    };
    fade.update(Some(&described), false, start);
    assert!(fade.large().is_some());
}

#[cfg(test)]
#[test]
pub(crate) fn large_box_of_a_world_item_comes_after_a_while() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let item = |name: &str| WindowRolloverDescription {
        text: name.to_owned(),
        argb: 0xffff_ffff,
        large_lines: vec!["Sharp".to_owned()],
    };
    let mut fade = RolloverFade::default();
    fade.update(Some(&item("Sword")), true, at(0));
    fade.update(Some(&item("Axe")), true, at(1499));
    assert!(fade.small().is_some() && fade.large().is_none());
    // Going from one thing straight to another does not start the wait over.
    fade.update(Some(&item("Axe")), true, at(1500));
    assert!(fade.large().is_some());
    fade.update(None, false, at(2000));
    fade.update(Some(&item("Axe")), true, at(2100));
    assert!(fade.large().is_none());
    fade.update(Some(&item("Axe")), false, at(2200));
    assert!(fade.large().is_some());
}
