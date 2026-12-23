//! What a player who is led by a stick would act on: with no cursor to point at things, it is
//! the best of what is around them and in front of them.

use super::*;

/// How far away someone to strike at is aimed at.
const STRIKE_REACH: f32 = 700.0;
/// How far away a thing to use, to take or to talk to is.
const USE_REACH: f32 = 200.0;
/// How far above the player's head or below their feet a thing to use may be.
const USE_RISE: f32 = 40.0;
/// Behind the player only what is this near counts.
const BEHIND_REACH: f32 = 110.0;
/// Someone to strike at goes before a thing to use that is this much nearer.
const STRIKE_LEAD: f32 = 160.0;
/// What is aimed at already stays so until something else is this much better.
const KEEPS_AIM: f32 = 0.7;

/// Where a player looks for something to act on.
pub struct AimQuery<'a> {
    pub position: [f32; 3],
    /// Which way the player faces, or is led, on the ground.
    pub heading: [f32; 2],
    pub collision: &'a crate::WorldCollisionMesh,
    pub swinging_actors: &'a BTreeSet<i32>,
    pub discipline_casting_actors: &'a BTreeSet<i32>,
    /// What is aimed at now.
    pub current: Option<i32>,
}

/// Where a thing is for one who looks for something to act on. A door hangs by a point far over
/// their head, and a counter may keep them from whoever stands behind it: it is the shape of a
/// thing that counts.
struct Place {
    /// The way to it on the ground.
    way: [f32; 2],
    /// How far it is from there to the edge of its shape.
    away: f32,
    /// How far it is above the head or below the feet.
    rise: f32,
    /// What there is of it to see.
    spots: [glam::Vec3; 2],
}

/// How far away a thing `away` to the edge of its shape seems, with those to the side seeming
/// further than those in front; `None` for one behind the back.
fn seeming_distance(heading: [f32; 2], way: [f32; 2], away: f32) -> Option<f32> {
    let length = way[0].hypot(way[1]);
    if length < 1.0 {
        return Some(away);
    }
    let ahead = (way[0] * heading[0] + way[1] * heading[1]) / length;
    (ahead > -0.2 || away < BEHIND_REACH).then_some(away * (1.7 - 0.7 * ahead))
}

impl GameRuntime {
    /// The thing to act on.
    pub fn aimed_thing(&self, query: &AimQuery) -> Option<i32> {
        let around = self.things_around(query, |guid, game_type, place| {
            self.worth_aiming_at(query, guid, game_type, place)
        });
        self.first_in_view(query, around)
    }

    /// Where `guid` is for the player.
    fn place_of(&self, query: &AimQuery, guid: i32) -> Option<Place> {
        let spot = self.thing_position(guid)?;
        let from = query.position;
        let head = from[2] + self.thing_top_height(self.current_player_guid());
        let thing = self.world_state.thing(guid);
        let rise = |foot: f32, top: f32| (foot - head).max(from[2] - top).max(0.0);
        if let Some(bounds) = self
            .thing_render_bounds
            .get(&guid)
            .filter(|_| thing.is_some_and(|thing| thing.collide_type == THING_COLLIDE_BBOX))
        {
            let turned = self.thing_orientation(guid).unwrap_or([0.0; 3]);
            let in_world = |point: [f32; 3]| {
                let turned = re_scene::thing_transform_vector_for_orientation(turned, point)?;
                Some(glam::Vec3::from_array(turned) + glam::Vec3::from_array(spot))
            };
            let [low, high] = [0, 1].map(|side| {
                std::array::from_fn::<f32, 3, _>(|axis| {
                    let (a, b) = (bounds.min[axis], bounds.max[axis]);
                    if side == 0 { a.min(b) } else { a.max(b) }
                })
            });
            let mut foot = f32::INFINITY;
            let mut top = f32::NEG_INFINITY;
            for corner in 0..8 {
                let corner = std::array::from_fn(|axis| [low, high][corner >> axis & 1][axis]);
                let z = in_world(corner)?.z;
                (foot, top) = (foot.min(z), top.max(z));
            }
            // The nearest of it to the player's chest, or to as high as it goes near that.
            let chest = (from[2] + head) * 0.5;
            let near = [from[0], from[1], chest.clamp(foot, top)];
            let near = re_scene::thing_inverse_transform_vector_for_orientation(
                turned,
                std::array::from_fn(|axis| near[axis] - spot[axis]),
            )?;
            let near = in_world(std::array::from_fn(|axis| {
                near[axis].clamp(low[axis], high[axis])
            }))?;
            let middle = in_world(std::array::from_fn(|axis| (low[axis] + high[axis]) * 0.5))?;
            let way = [near.x - from[0], near.y - from[1]];
            return Some(Place {
                way,
                away: way[0].hypot(way[1]),
                rise: rise(foot, top),
                spots: [middle, near],
            });
        }
        let height = self.thing_top_height(guid);
        let radius = thing
            .map(|thing| f32::from_bits(thing.collide_radius_bits))
            .filter(|radius| radius.is_finite() && *radius >= 0.0)
            .unwrap_or(0.0);
        let way = [spot[0] - from[0], spot[1] - from[1]];
        let spot = glam::Vec3::from_array(spot);
        Some(Place {
            way,
            away: (way[0].hypot(way[1]) - radius).max(0.0),
            rise: rise(spot.z, spot.z + height),
            spots: [0.5, 0.95].map(|share| spot + glam::Vec3::Z * height * share),
        })
    }

    /// Whether `guid` is near enough to be aimed at, wherever the player looks.
    pub fn can_be_aimed_at(&self, query: &AimQuery, guid: i32) -> bool {
        self.thing_game_types
            .get(&guid)
            .zip(self.place_of(query, guid))
            .is_some_and(|(&game_type, place)| {
                self.worth_aiming_at(query, guid, game_type, &place)
                    .is_some()
            })
    }

    /// The next thing to aim at to the right or to the left of the one aimed at now, as seen
    /// by one who looks along the heading. After the last comes the first.
    pub fn next_aimed_thing(&self, query: &AimQuery, to_right: bool) -> Option<i32> {
        let [ahead_x, ahead_y] = query.heading;
        let mut across: Vec<(f32, i32)> = self
            .thing_game_types
            .keys()
            .copied()
            .filter(|&guid| guid != 0 && guid != self.current_player_guid())
            .filter(|&guid| self.can_be_aimed_at(query, guid) && self.in_view(query, guid))
            .filter_map(|guid| {
                let way = self.place_of(query, guid)?.way;
                let ahead = way[0] * ahead_x + way[1] * ahead_y;
                let right = way[0] * ahead_y - way[1] * ahead_x;
                Some((right.atan2(ahead), guid))
            })
            .collect();
        across.sort_by(|(a, first), (b, second)| a.total_cmp(b).then(first.cmp(second)));
        let count = across.len();
        let now = across
            .iter()
            .position(|(_, guid)| query.current == Some(*guid));
        let next = match now {
            Some(place) if to_right => (place + 1) % count,
            Some(place) => (place + count - 1) % count,
            // The nearest to the way the player looks.
            None => {
                across
                    .iter()
                    .enumerate()
                    .min_by(|(_, (a, _)), (_, (b, _))| a.abs().total_cmp(&b.abs()))?
                    .0
            }
        };
        Some(across[next].1)
    }

    /// How much nearer than it is a thing counts, if it is one to act on from where the
    /// player stands.
    fn worth_aiming_at(
        &self,
        query: &AimQuery,
        guid: i32,
        game_type: u32,
        place: &Place,
    ) -> Option<f32> {
        // What has no shape cannot be pointed at either.
        if !self.world_state.thing(guid)?.has_collision_shape() {
            return None;
        }
        let player_guid = self.current_player_guid();
        let action = self.rollover_default_action(player_guid, guid, game_type)?;
        let strikes = action == RolloverAction::Attack
            && matches!(game_type, THING_TYPE_ACTOR | THING_TYPE_PLAYER);
        let near = if strikes {
            place.away <= STRIKE_REACH
        } else {
            place.away <= USE_REACH && place.rise <= USE_RISE
        };
        if !near
            || !self.rollover_candidate_allowed(
                player_guid,
                guid,
                game_type,
                0,
                0.0,
                query.swinging_actors,
                query.discipline_casting_actors,
            )
        {
            return None;
        }
        // Much of what stands about can be clicked on to no effect.
        if game_type == THING_TYPE_PROP && !self.hears_clicks(guid) {
            return None;
        }
        self.click_target_for_thing(guid, query.position)?;
        Some(if strikes { STRIKE_LEAD } else { 0.0 })
    }

    /// The one to use the chosen discipline on, among those it works on.
    pub fn aimed_discipline_target(&self, query: &AimQuery) -> Option<i32> {
        let player_guid = self.current_player_guid();
        let (flags, max_distance) = self.selected_discipline_targeting(player_guid)?;
        let flags = flags & !DISCIPLINE_TARGET_AREA;
        let around = self.things_around(query, |guid, game_type, _| {
            (self.discipline_object_target_allowed(
                player_guid,
                guid,
                runtime_kind_for_thing_type(game_type),
                flags,
                max_distance,
            ) && self.rollover_candidate_allowed(
                player_guid,
                guid,
                game_type,
                flags,
                max_distance,
                query.swinging_actors,
                query.discipline_casting_actors,
            ))
            .then_some(0.0)
        });
        self.first_in_view(query, around)
    }

    /// The things around the player that `takes` accepts, the best first. `takes` is given a
    /// thing, its type and where it is, and tells how much nearer than it is it counts.
    fn things_around(
        &self,
        query: &AimQuery,
        takes: impl Fn(i32, u32, &Place) -> Option<f32>,
    ) -> Vec<(f32, i32)> {
        let player_guid = self.current_player_guid();
        let mut around: Vec<_> = self
            .thing_game_types
            .iter()
            .filter(|&(&guid, _)| guid != 0 && guid != player_guid)
            .filter_map(|(&guid, &game_type)| {
                let place = self.place_of(query, guid)?;
                let mut seems = seeming_distance(query.heading, place.way, place.away)?;
                seems -= takes(guid, game_type, &place)?;
                if query.current == Some(guid) {
                    seems = seems.min(seems * KEEPS_AIM);
                }
                Some((seems, guid))
            })
            .collect();
        around.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        around
    }

    fn first_in_view(&self, query: &AimQuery, around: Vec<(f32, i32)>) -> Option<i32> {
        around
            .into_iter()
            .map(|(_, guid)| guid)
            .find(|&guid| self.in_view(query, guid))
    }

    /// Whether no wall hides `guid` from the player.
    pub fn in_view(&self, query: &AimQuery, guid: i32) -> bool {
        let player_guid = self.current_player_guid();
        let (Some(spot), Some(place)) = (self.thing_position(guid), self.place_of(query, guid))
        else {
            return false;
        };
        let eyes = glam::Vec3::from_array(query.position)
            + glam::Vec3::Z * self.thing_top_height(player_guid) * 0.7;
        let is_actor = self.world_state.actor(guid).is_some();
        place.spots.into_iter().any(|seen| {
            if is_actor {
                return self.sees_point_of(player_guid, eyes, guid, seen, query.collision);
            }
            // A thing set into a wall is in view up to its front.
            let way = seen - eyes;
            let Some(direction) = way.try_normalize() else {
                return true;
            };
            let ray = ScreenRay {
                origin: eyes,
                direction,
                max_distance: way.length(),
            };
            let front = self
                .ray_distance_to_runtime_thing(ray, guid, spot)
                .unwrap_or(ray.max_distance);
            rollover_world_occlusion_clear(query.collision, eyes, direction, front)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_in_front_seem_nearer_than_those_beside_and_behind() {
        let seems = |x: f32, y: f32| seeming_distance([1.0, 0.0], [x, y], x.hypot(y));
        assert_eq!(seems(200.0, 0.0), Some(200.0));
        assert!(seems(0.0, 200.0) > seems(250.0, 0.0));
        assert_eq!(seems(-200.0, 0.0), None);
        assert!(seems(-60.0, 0.0).is_some());
    }
}
