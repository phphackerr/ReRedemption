//! The marks that shots, blasts and thrown pieces leave on the world.

use super::*;

/// The most marks there can be at once.
const MOST_MARKS: usize = 500;
/// How long the mark of something that hit a wall lasts.
const HIT_MARK_MS: f32 = 20_000.0;
/// How long a mark takes to go away at the end of its time.
const MARK_GOES_MS: f32 = 2_000.0;

#[derive(Debug, Clone)]
struct WindowMark {
    mark: re_render::SurfaceMark,
    made_at: Instant,
    life_ms: f32,
}

/// The marks on the walls of the place at play.
#[derive(Debug, Default)]
pub(crate) struct WindowMarks {
    slots: Vec<Option<WindowMark>>,
    changed: bool,
}

impl WindowMarks {
    /// Forgets the marks of a place that is left.
    pub(crate) fn clear(&mut self) {
        self.slots.clear();
        self.changed = true;
    }

    /// Keeps a mark in the first free place out of `most`, or in place of the first mark when
    /// there is none.
    fn keep(&mut self, mark: WindowMark, most: usize) {
        if most == 0 {
            return;
        }
        self.changed = true;
        self.slots.truncate(most);
        if let Some(free) = self.slots.iter_mut().find(|slot| slot.is_none()) {
            *free = Some(mark);
        } else if self.slots.len() < most {
            self.slots.push(Some(mark));
        } else {
            self.slots[0] = Some(mark);
        }
    }

    /// The marks to be drawn from now on, unless they are the same as before.
    fn advance(&mut self, now: Instant) -> Option<Vec<re_render::SurfaceMark>> {
        for slot in &mut self.slots {
            let Some(mark) = slot else {
                continue;
            };
            let age = now.saturating_duration_since(mark.made_at).as_secs_f32() * 1000.0;
            let left = mark.life_ms - age;
            let strength = (left / MARK_GOES_MS).min(1.0);
            if strength != mark.mark.strength {
                mark.mark.strength = strength;
                self.changed = true;
            }
            if left <= 0.0 {
                *slot = None;
            }
        }
        std::mem::take(&mut self.changed).then(|| {
            let marks = self.slots.iter().flatten();
            marks.map(|mark| mark.mark.clone()).collect()
        })
    }
}

impl WindowShell {
    pub(crate) fn leave_mark(
        &mut self,
        throw: &re_render::MarkThrow,
        life_ms: f32,
        now: Instant,
    ) -> usize {
        let most = self.options.most_marks().min(MOST_MARKS);
        let Some(renderer) = self.scene_renderer.as_ref().filter(|_| most > 0) else {
            return 0;
        };
        let pieces = renderer.throw_mark(throw);
        let count = pieces.len();
        for mark in pieces {
            let mark = WindowMark {
                mark,
                made_at: now,
                life_ms,
            };
            self.surface_marks.keep(mark, most);
        }
        count
    }

    /// Something thrown or shot leaves its mark on the surface it hits.
    pub(crate) fn leave_hit_mark(
        &mut self,
        projectile: &WindowActiveProjectile,
        position: [f32; 3],
        normal: [f32; 3],
        now: Instant,
    ) {
        let Some(material_name) = projectile.source.projectile_world_effect() else {
            return;
        };
        let Some(runtime) = &mut self.script_runtime else {
            return;
        };
        // The mark is turned any way, whether or not there is room for one.
        let yaw_degrees = runtime.next_game_random_unit() * 360.0;
        let size = runtime
            .world_state
            .thing(projectile.projectile_guid)
            .filter(|thing| thing.collide_type != THING_COLLIDE_NONE)
            .map_or(0.0, |thing| f32::from_bits(thing.collide_radius_bits) * 2.0);
        let throw = re_render::MarkThrow {
            position,
            facing: normal,
            yaw_degrees,
            size,
            material_name,
        };
        self.leave_mark(&throw, HIT_MARK_MS, now);
    }

    /// A step of an explosion's script that scorches what is around.
    pub(crate) fn leave_explosion_mark(
        &mut self,
        explosion: &WindowActiveExplosion,
        event: &re_formats::ExplosionEvent,
        now: Instant,
    ) {
        let Some(material_name) = explosion.mark_material.as_deref() else {
            return;
        };
        let argument = |index: usize| event.arguments.get(index);
        let size = argument(0).map_or(64.0, |size| size.parse().unwrap_or(0.0));
        let life_ms = argument(1).map_or(20_000, |life| parse_nex_atoi(life).wrapping_abs());
        if life_ms == 0 {
            return;
        }
        let orientation = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(explosion.explosion_guid))
            .and_then(|thing| thing.orientation_bits)
            .map_or([0.0; 3], |bits| bits.map(f32::from_bits));
        let up = [0.0, 0.0, 1.0];
        let throw = re_render::MarkThrow {
            position: explosion.position,
            facing: re_scene::thing_transform_vector_for_orientation(orientation, up).unwrap_or(up),
            yaw_degrees: 0.0,
            size,
            material_name,
        };
        self.leave_mark(&throw, life_ms as f32, now);
    }

    pub(crate) fn sync_surface_marks(&mut self, now: Instant) {
        let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer)
        else {
            return;
        };
        if let Some(marks) = self.surface_marks.advance(now) {
            scene_renderer.set_marks(renderer.device(), renderer.queue(), marks);
        }
    }
}

#[test]
fn a_mark_takes_the_first_free_place_and_goes_away_in_time() {
    let start = Instant::now();
    let after = |ms: u64| start + Duration::from_millis(ms);
    let mark = |name: &str, life_ms| WindowMark {
        mark: re_render::SurfaceMark {
            corners: Vec::new(),
            plane: [0.0; 4],
            material_name: name.into(),
            strength: 1.0,
        },
        made_at: start,
        life_ms,
    };
    let mut marks = WindowMarks::default();
    let names = |marks: Option<Vec<re_render::SurfaceMark>>| {
        let marks = marks.expect("Nothing has changed");
        marks
            .into_iter()
            .map(|it| it.material_name)
            .collect::<String>()
    };
    marks.keep(mark("a", 5_000.0), 2);
    marks.keep(mark("b", 9_000.0), 2);
    assert_eq!(names(marks.advance(after(0))), "ab");
    // The first one makes way when there is no room.
    marks.keep(mark("c", 5_000.0), 2);
    assert_eq!(names(marks.advance(after(2_000))), "cb");
    assert!(marks.advance(after(2_500)).is_none());
    let fading = marks.advance(after(4_000)).expect("It does not fade");
    assert_eq!([fading[0].strength, fading[1].strength], [0.5, 1.0]);
    assert_eq!(names(marks.advance(after(5_000))), "b");
    marks.keep(mark("d", 20_000.0), 2);
    assert_eq!(names(marks.advance(after(5_100))), "db");
    marks.keep(mark("e", 20_000.0), 0);
    assert!(marks.advance(after(5_200)).is_none());
}
