//! What the launcher's window paints itself: its background, its emblem and its icons. The phone's
//! launcher looks the same; see `Backdrop.kt` and `Icons.kt`.

use fused::prelude::{Canvas, Corner, Gradient, GradientShape, Image, Paint, Rect, with_opacity};
use std::{cell::Cell, f64::consts::TAU, sync::OnceLock};

const NIGHT: u32 = 0x070505;
const FRESH_BLOOD: u32 = 0xe5404a;
const CLEAR: u32 = 0xff000000;

/// Seconds between the pictures of what moves slowly.
const SLOW: f32 = 1. / 31.;

/// Goes from -1 to 1 and back in this many seconds.
fn wave(time: f64, seconds: f64) -> f32 {
    (time * TAU / seconds).sin() as f32
}

fn gradient(shape: GradientShape, stops: &[(f32, u32)]) -> Paint {
    Paint::Gradient(Gradient {
        shape,
        stops: stops.to_vec(),
    })
}

struct Ember {
    across: f32,
    start: f32,
    seconds: f32,
    sway: f32,
    size: f32,
    glow: f32,
}

/// The same embers in every window.
fn embers() -> &'static [Ember] {
    static EMBERS: OnceLock<Vec<Ember>> = OnceLock::new();
    EMBERS.get_or_init(|| {
        let mut seed = 7_u32;
        let mut random = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32
        };
        let ember = |_| Ember {
            across: random(),
            start: random(),
            seconds: 9. + random() * 14.,
            sway: 0.01 + random() * 0.03,
            size: 0.8 + random() * 1.8,
            glow: 0.25 + random() * 0.55,
        };
        (0..42).map(ember).collect()
    })
}

/// Darkness with a glow of blood behind the emblem, and embers going up.
pub(crate) fn backdrop(canvas: &mut Canvas, area: Rect) {
    canvas.animate_in(SLOW);
    let now = canvas.time();
    let fill = |canvas: &mut Canvas, paint| canvas.fill(area, Corner::Round(0.), &paint);
    fill(canvas, Paint::Color(NIGHT));
    let strength = 0.62 + 0.1 * wave(now, 6.);
    let glow = GradientShape::Circle {
        at: (0.27, 0.5),
        radius: area.width.max(area.height) * (0.52 + 0.03 * wave(now, 6.)),
    };
    let red = with_opacity(0x6b0a12, strength);
    let dim = with_opacity(0x2e060a, strength * 0.8);
    fill(
        canvas,
        gradient(
            glow,
            &[(0., red), (0.45, dim), (1., with_opacity(0x2e060a, 0.))],
        ),
    );
    for ember in embers() {
        let age = (now / f64::from(ember.seconds) + f64::from(ember.start)).fract() as f32;
        let x = ember.across + ember.sway * (age * 9. + ember.start * 6.).sin();
        // It lights up, and dies away before it is at the top.
        let light = (age * 5.).min(1.) * (1. - age) * ember.glow;
        let at = (
            area.x + area.width * x,
            area.y + area.height * (1.02 - age * 0.95),
        );
        let around = with_opacity(FRESH_BLOOD, light * 0.25);
        canvas.circle(at, ember.size * 3., &Paint::Color(around));
        let core = with_opacity(0xff9a6b, light);
        canvas.circle(at, ember.size * 0.8, &Paint::Color(core));
    }
    let floor = [
        (0.6, with_opacity(NIGHT, 0.)),
        (1., with_opacity(NIGHT, 0.85)),
    ];
    fill(canvas, gradient(GradientShape::Linear(180.), &floor));
}

/// The parts of the emblem lie in pictures of the same size.
struct Parts {
    letter: Image,
    lower: Image,
    upper: Image,
}

static PARTS: OnceLock<Option<Parts>> = OnceLock::new();
/// Width and height of those pictures.
const EMBLEM: (f32, f32) = (795., 958.);

/// Reads the emblem's pictures. It takes a moment, so the window does not wait for it.
pub(super) fn load() {
    macro_rules! picture {
        ($name:literal) => {
            include_bytes!(concat!(
                "../../../re_android/app/src/main/res/drawable-nodpi/",
                $name
            ))
        };
    }
    PARTS.get_or_init(|| {
        std::thread::scope(|scope| {
            let read = |file: &'static [u8]| scope.spawn(move || Image::decode(file).ok());
            let letter = read(picture!("letter.webp"));
            let lower = read(picture!("jaw_lower.webp"));
            let upper = read(picture!("jaw_upper.webp"));
            Some(Parts {
                letter: letter.join().ok()??,
                lower: lower.join().ok()??,
                upper: upper.join().ok()??,
            })
        })
    });
}

/// How long the fangs take to open, and then to snap together, in seconds.
const OPENING: f64 = 0.19;
const SNAPPING: f64 = 0.13;
/// The time from the press of the button to the moment when it gets dark.
pub(crate) const BITE: std::time::Duration = std::time::Duration::from_millis(410);

/// How far the fangs are closed this long after the bite began: 0 at rest and 1 when closed.
fn bite(seconds: f64) -> f32 {
    const OPEN: f32 = -0.22;
    let opening = (seconds / OPENING).clamp(0., 1.) as f32;
    let snapping = ((seconds - OPENING) / SNAPPING).clamp(0., 1.) as f32;
    let smooth = opening * opening * (3. - 2. * opening);
    OPEN * smooth + (1. - OPEN) * snapping * snapping
}

/// The fangs around the letter. They breathe, and bite when `biting` becomes true.
pub(crate) fn emblem(biting: impl Fn() -> bool) -> impl Fn(&mut Canvas, Rect) {
    let since = Cell::new(None);
    move |canvas, area| {
        canvas.animate_in(SLOW);
        let Some(Some(parts)) = PARTS.get() else {
            return;
        };
        let now = canvas.time();
        let bite = if biting() {
            canvas.animate();
            let start = since.get().unwrap_or(now);
            since.set(Some(start));
            bite(now - start)
        } else {
            since.set(None);
            0.
        };
        let factor = (area.width / EMBLEM.0).min(area.height / EMBLEM.1);
        let (width, height) = (EMBLEM.0 * factor, EMBLEM.1 * factor);
        let whole = Rect {
            x: area.x + (area.width - width) / 2.,
            y: area.y + (area.height - height) / 2.,
            width,
            height,
        };
        let middle = (whole.x + width / 2., whole.y + height / 2.);
        canvas.scaled(middle, 1. - 0.06 * bite.max(0.), |canvas| {
            canvas.draw_faded_image(&parts.letter, whole, 0.93 + 0.07 * wave(now, 2.5));
        });
        let shift = height * (0.115 * bite + 0.006 * wave(now, 5.));
        for (jaw, y) in [
            (&parts.lower, whole.y - shift),
            (&parts.upper, whole.y + shift),
        ] {
            canvas.draw_image(jaw, Rect { y, ..whole });
        }
    }
}

/// The edge of the button that starts the game, and a gleam that runs over it now and then.
pub(crate) fn gleam(canvas: &mut Canvas, area: Rect) {
    let corner = Corner::Cut(12.);
    let edge = gradient(
        GradientShape::Linear(180.),
        &[(0., 0xf07a80), (1., 0x7d1820)],
    );
    canvas.stroke(area, corner, 1., &edge);
    let place = (canvas.time() % 5.) as f32 / 0.9;
    if place > 1. {
        return;
    }
    canvas.animate();
    let width = area.height * 1.2;
    let light = Rect {
        x: area.x - width + (area.width + width) * place,
        width,
        ..area
    };
    let white = with_opacity(0xffffff, 0.2);
    let shape = GradientShape::Linear(90.);
    let stops = [
        (0., with_opacity(white, 0.)),
        (0.5, white),
        (1., with_opacity(white, 0.)),
    ];
    canvas.clipped_to(area, corner, |canvas| {
        canvas.fill(light, Corner::Round(0.), &gradient(shape, &stops));
    });
}

/// Pictures made of lines, in a square of 24.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    Back,
    Folder,
    Forward,
    Settings,
}

impl Icon {
    fn path(self) -> &'static str {
        match self {
            Self::Back => "M14.5 5 L7.5 12 L14.5 19",
            Self::Forward => "M9.5 5 L16.5 12 L9.5 19",
            Self::Folder => "M3 6.5 L5 5 L9.5 5 L11.5 7.5 L21 7.5 L21 17.5 L19 19.5 L3 19.5 Z",
            Self::Settings => {
                "M4 7 L13 7 M19 7 L20 7 M16 4.5 L18.5 7 L16 9.5 L13.5 7 Z \
                 M4 16.5 L5 16.5 M11 16.5 L20 16.5 M8 14 L10.5 16.5 L8 19 L5.5 16.5 Z"
            }
        }
    }
}

pub(crate) fn icon(icon: Icon) -> impl Fn(&mut Canvas, Rect) {
    move |canvas, area| {
        canvas.translated(area.x, area.y, |canvas| {
            canvas.scaled((0., 0.), area.width / 24., |canvas| {
                canvas.stroke_path(icon.path(), 1.6, 0xa0938a);
            });
        });
    }
}

/// The colors of a line that can be the open or the chosen one: of its mark and of its text.
pub(crate) fn tab_colors(open: bool) -> (u32, u32) {
    if open {
        (FRESH_BLOOD, 0xefe6da)
    } else {
        (CLEAR, 0xa0938a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fangs_open_before_they_close() {
        assert_eq!(bite(0.), 0.);
        assert!((bite(OPENING) + 0.22).abs() < 1e-3);
        assert!((bite(OPENING + SNAPPING) - 1.).abs() < 1e-3);
        assert!((bite(60.) - 1.).abs() < 1e-3);
        assert!(OPENING + SNAPPING < BITE.as_secs_f64());
    }

    #[test]
    fn embers_lie_all_over_the_window() {
        let across = |from: f32| {
            let near = |ember: &&Ember| (from..from + 0.25).contains(&ember.across);
            embers().iter().filter(near).count()
        };
        assert!(
            [0., 0.25, 0.5, 0.75]
                .into_iter()
                .all(|from| across(from) > 4)
        );
    }
}
