//! What a player who is led by a stick would act on: with no cursor to point at things, it is
//! the best of what is around them and in front of them.

use super::*;

/// How far away someone to strike at is aimed at.
const STRIKE_REACH: f32 = 700.0;
/// How far away a thing to use, to take or to talk to is.
const USE_REACH: f32 = 230.0;
/// How much higher or lower a thing to use may be.
const USE_RISE: f32 = 130.0;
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

/// How far away a thing seems, with those to the side seeming further than those in front;
/// `None` for one behind the back.
fn seeming_distance(position: [f32; 3], heading: [f32; 2], spot: [f32; 3]) -> Option<f32> {
    let way = [spot[0] - position[0], spot[1] - position[1]];
    let away = way[0].hypot(way[1]);
    if away < 1.0 {
        return Some(away);
    }
    let ahead = (way[0] * heading[0] + way[1] * heading[1]) / away;
    (ahead > -0.2 || away < BEHIND_REACH).then_some(away * (1.7 - 0.7 * ahead))
}

impl GameRuntime {
    /// The thing to act on.
    pub fn aimed_thing(&self, query: &AimQuery) -> Option<i32> {
        let around = self.things_around(query, |guid, game_type, distance, rise| {
            self.worth_aiming_at(query, guid, game_type, distance, rise)
        });
        self.first_in_view(query, around)
    }

    /// Whether `guid` is near enough to be aimed at, wherever the player looks.
    pub fn can_be_aimed_at(&self, query: &AimQuery, guid: i32) -> bool {
        self.thing_game_types
            .get(&guid)
            .zip(self.thing_position(guid))
            .is_some_and(|(&game_type, spot)| {
                let distance = (spot[0] - query.position[0]).hypot(spot[1] - query.position[1]);
                let rise = spot[2] - query.position[2];
                self.worth_aiming_at(query, guid, game_type, distance, rise)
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
                let spot = self.thing_position(guid)?;
                let way = [spot[0] - query.position[0], spot[1] - query.position[1]];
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
        distance: f32,
        rise: f32,
    ) -> Option<f32> {
        let player_guid = self.current_player_guid();
        let action = self.rollover_default_action(player_guid, guid, game_type)?;
        let strikes = action == RolloverAction::Attack
            && matches!(game_type, THING_TYPE_ACTOR | THING_TYPE_PLAYER);
        let near = if strikes {
            distance <= STRIKE_REACH
        } else {
            distance <= USE_REACH && rise.abs() <= USE_RISE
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
        let around = self.things_around(query, |guid, game_type, _, _| {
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
    /// thing, its type, how far away and how much higher it is, and tells how much nearer than
    /// it is it counts.
    fn things_around(
        &self,
        query: &AimQuery,
        takes: impl Fn(i32, u32, f32, f32) -> Option<f32>,
    ) -> Vec<(f32, i32)> {
        let player_guid = self.current_player_guid();
        let mut around: Vec<_> = self
            .thing_game_types
            .iter()
            .filter(|&(&guid, _)| guid != 0 && guid != player_guid)
            .filter_map(|(&guid, &game_type)| {
                let spot = self.thing_position(guid)?;
                let mut seems = seeming_distance(query.position, query.heading, spot)?;
                let distance = (spot[0] - query.position[0]).hypot(spot[1] - query.position[1]);
                seems -= takes(guid, game_type, distance, spot[2] - query.position[2])?;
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
    fn in_view(&self, query: &AimQuery, guid: i32) -> bool {
        let player_guid = self.current_player_guid();
        let Some(spot) = self.thing_position(guid) else {
            return false;
        };
        if self.world_state.actor(guid).is_some() {
            return self.actor_in_sight(player_guid, query.position, guid, spot, query.collision);
        }
        // A thing set into a wall is in view up to its front.
        let eyes = glam::Vec3::from_array(query.position)
            + glam::Vec3::Z * self.thing_top_height(player_guid) * 0.7;
        let middle =
            glam::Vec3::from_array(spot) + glam::Vec3::Z * self.thing_top_height(guid) * 0.5;
        let way = middle - eyes;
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_in_front_seem_nearer_than_those_beside_and_behind() {
        let seems = |x: f32, y: f32| seeming_distance([0.0; 3], [1.0, 0.0], [x, y, 0.0]);
        assert_eq!(seems(200.0, 0.0), Some(200.0));
        assert!(seems(0.0, 200.0) > seems(250.0, 0.0));
        assert_eq!(seems(-200.0, 0.0), None);
        assert!(seems(-60.0, 0.0).is_some());
    }
}
