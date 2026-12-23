//! Walks every level of the game with a stick.

use crate::*;
use re_game::{WalkRoute, WorldCollisionMesh};

/// The most of the small steps between squares that a click could not lead over.
const BEYOND: f32 = 0.001;
/// How wide the player is.
const RADIUS: f32 = 20.0;
/// How far a runner comes in a frame.
const STEP: f32 = 250.0 / 60.0;
/// The most of the places a click leads to that a stick may not reach: a few lie beyond walls
/// a click goes through.
const MISSED: f32 = 0.01;

struct Dice(u32);

impl Dice {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as usize % end.max(1)
    }
}

fn level_floors(
    provider: &re_assets::AssetProvider,
    name: &str,
) -> Option<(WorldCollisionMesh, Vec<[f32; 3]>)> {
    let plan = re_scene::build_render_level_plan(provider, name).ok()?;
    let upload = re_scene::build_scene_upload(&plan);
    let (mesh, _) = build_world_collision_mesh_from_upload(provider, &upload, &plan)?;
    let world = upload.world.as_ref()?;
    let spots = world.indices.chunks_exact(3).filter_map(|corners| {
        let corners = corners
            .iter()
            .map(|&at| world.vertices[at as usize].position);
        let [x, y, z] = corners
            .map(|at| glam::Vec3::from_array(at) / 3.0)
            .sum::<glam::Vec3>()
            .to_array();
        let floor = mesh.walk_floor_near(x, y, z, 1.0, 1.0)?;
        let spot = [x, y, floor.z];
        let spot = mesh
            .keep_off_walls(spot, floor.triangle_index, RADIUS)
            .unwrap_or(spot);
        mesh.can_steer_from(spot).then_some(spot)
    });
    let spots = spots.collect::<Vec<_>>();
    (!spots.is_empty()).then_some((mesh, spots))
}

fn away(from: [f32; 3], to: [f32; 3]) -> f32 {
    (to[0] - from[0]).hypot(to[1] - from[1])
}

/// Everywhere a stick leads from `start`, one spot for each small square of the floor with the
/// one it was gone to from, and the highest single step on the way.
fn wander(mesh: &WorldCollisionMesh, start: [f32; 3]) -> (Vec<[[f32; 3]; 2]>, f32) {
    const SQUARE: f32 = 24.0;
    let square = |at: [f32; 3]| {
        let [x, y] = [at[0], at[1]].map(|at| (at / SQUARE).floor() as i32);
        (x, y, (at[2] / 48.0).round() as i32)
    };
    let mut seen = std::collections::HashSet::from([square(start)]);
    let mut spots = vec![[start; 2]];
    let mut next = 0;
    let mut highest = 0.0f32;
    while let Some(&[spot, _]) = spots.get(next) {
        next += 1;
        for turn in 0..12 {
            let (y, x) = (turn as f32 * std::f32::consts::TAU / 12.0).sin_cos();
            let mut at = spot;
            for _ in 0..8 {
                let Some(step) = mesh.steer(at, [x, y], STEP, RADIUS, |_| true) else {
                    break;
                };
                highest = highest.max((step.position[2] - at[2]).abs());
                at = step.position;
                if seen.insert(square(at)) {
                    spots.push([at, spot]);
                }
            }
        }
    }
    (spots, highest)
}

#[test]
#[ignore = "GAME_DATA"]
fn a_stick_leads_where_a_click_does() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut names = provider
        .enumerate("Levels")
        .into_iter()
        .map(|entry| entry.relative_path)
        .filter(|name| name.to_ascii_lowercase().ends_with(".nil"))
        .collect::<Vec<_>>();
    names.sort();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let totals = std::sync::Mutex::new([0usize; 5]);
    std::thread::scope(|scope| {
        for _ in 0..12 {
            scope.spawn(|| {
                while let Some(name) =
                    names.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let Some((mesh, spots)) = level_floors(&provider, name) else {
                        println!("{name}: no floors");
                        continue;
                    };
                    let mut dice = Dice(7);
                    let goals = (0..300).map(|_| spots[dice.below(spots.len())]).collect::<Vec<_>>();
                    let clicked = |from: [f32; 3]| {
                        let goes = |to: &&[f32; 3]| {
                            matches!(mesh.walk_route(from, **to, RADIUS, true), WalkRoute::Through(_))
                        };
                        goals.iter().filter(goes).copied().collect::<Vec<_>>()
                    };
                    let start = (0..12).map(|_| spots[dice.below(spots.len())]).max_by_key(|&from| clicked(from).len()).unwrap();
                    let goals = clicked(start);
                    let (reached, highest) = wander(&mesh, start);
                    let is_missed = |goal: &&[f32; 3]| {
                        let near = |[at, _]: &[[f32; 3]; 2]| {
                            away(*at, **goal) < 45.0 && (at[2] - goal[2]).abs() < 50.0
                        };
                        !reached.iter().any(near)
                    };
                    let missed = goals.iter().filter(is_missed).collect::<Vec<_>>();
                    let lost = reached.iter().filter(|&&[at, _]| !mesh.can_steer_from(at)).count();
                    let closed = |[at, from]: &&[[f32; 3]; 2]| {
                        mesh.walk_route(*from, *at, RADIUS, true) == WalkRoute::Closed
                    };
                    let beyond = reached.iter().filter(closed).collect::<Vec<_>>();
                    println!(
                        "{name}: {} missed of {}, {} beyond, {lost} lost, highest step {highest:.0}, \
                         from {start:.0?} {:.0?} {:.0?}",
                        missed.len(),
                        goals.len(),
                        beyond.len(),
                        missed.first(),
                        beyond.first(),
                    );
                    let counts = [goals.len(), missed.len(), reached.len(), beyond.len(), lost];
                    let mut totals = totals.lock().unwrap();
                    for (total, count) in totals.iter_mut().zip(counts) {
                        *total += count;
                    }
                }
            });
        }
    });
    let [ways, missed, squares, beyond, lost] = *totals.lock().unwrap();
    println!("ways {ways}, missed {missed}, squares {squares}, beyond {beyond}, lost {lost}");
    assert_eq!(lost, 0);
    assert!((missed as f32) < ways as f32 * MISSED);
    assert!((beyond as f32) < squares as f32 * BEYOND);
    Ok(())
}
