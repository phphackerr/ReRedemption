//! What wounds and deaths look like: blood, sparks and flames, pieces of bodies, and the bones a
//! vampire leaves.

use super::*;

/// The places of a model things are fastened to or fly from.
pub(crate) const HEAD_TAG: i32 = 0x13;
const NECK_TAG: i32 = 0x12;

const DAMAGE_ELECTRIC: i32 = 3;
const DAMAGE_FIRE: i32 = 4;
const DAMAGE_SUN: i32 = 5;
const DAMAGE_FAITH: i32 = 6;
const DAMAGE_COLD: i32 = 7;
const DAMAGE_POISON: i32 = 8;
const DAMAGE_DISEASE: i32 = 9;

/// Of what an actor is made.
const NO_BLOOD: i32 = 0x10;
const BURSTS: i32 = 0x20;
const BURSTS_WHEN_HIT_HARD: i32 = 0x40;
const LOSES_HEAD: i32 = 0x1_0000;
const LEAVES_NO_BONES: i32 = 0x400_0000;
const KEEPS_WHOLE: i32 = 0x800_0000;

/// A weapon's attack that can take a head off.
const TAKES_HEADS: u32 = 0x40;

const BLOOD: &str = "blood0";
const BLOOD_MS: u32 = 300;
/// The share of a wounded body, and of a dead one, that burns, freezes or sparks.
const WOUND_SHARE: f32 = 0.25;
const DEATH_SHARE: f32 = 0.33;
/// How long that lasts for each point of damage, and on the dead.
const WOUND_MS_PER_DAMAGE: f32 = 80.0;
const DEATH_MS: u32 = 8_000;

/// A blow this hard is a quick death.
const QUICK_DEATH_DAMAGE: f32 = 19.0;
const PIECE_DAMAGE: f32 = 5.0;
const BURST_DAMAGE: f32 = 80.0;
const BURST_PIECES: usize = 8;
const PIECE_SPEED: f32 = 20.0;

const BONES_MS: u32 = 5_000;
const BODY_DISSOLVES_MS: f32 = 1_000.0;
const DEATH_SMOKE_MS: u32 = 1_000;

/// How an actor falls when it dies of a wound.
pub(crate) fn death_motion(staked: bool, damage: f32, damage_type: i32) -> i32 {
    if staked {
        MOTION_DEATHSTAKED
    } else if damage > QUICK_DEATH_DAMAGE {
        MOTION_DEATHQUICK
    } else if matches!(damage_type, DAMAGE_SUN | DAMAGE_FAITH) {
        MOTION_DEATHSUNLIGHT
    } else {
        MOTION_DEATHSLOW
    }
}

/// What a body is made of, for the looks of its wounds.
struct Body {
    flags: i32,
    vampire: bool,
    template_name: String,
    metadata: re_scene::ThingTemplateMetadata,
    bones: usize,
    is_player: bool,
}

impl WindowShell {
    fn body_of(&mut self, actor_guid: i32) -> Option<Body> {
        let bones = self.model_bone_count(actor_guid);
        let runtime = self.script_runtime.as_ref()?;
        let actor = runtime.world_state.actor(actor_guid)?;
        let flags = actor.flags;
        let vampire = runtime.actor_archetype_value(actor_guid) == ACTOR_KIND_VAMPIRE;
        let is_player = runtime.thing_game_types.get(&actor_guid) == Some(&THING_TYPE_PLAYER);
        let template_name = runtime.thing_template_name(actor_guid)?;
        let metadata = self
            .render_build_cache
            .thing_template_metadata(&self.provider, &template_name)
            .ok()
            .flatten()?;
        Some(Body {
            flags,
            vampire,
            template_name,
            metadata,
            bones,
            is_player,
        })
    }

    /// The player may not want to see any blood: then there are no pieces and no bones either.
    fn bloodless(&self) -> bool {
        self.options.checked("opgpbloodon")
    }

    fn chance(&mut self) -> f32 {
        self.script_runtime
            .as_mut()
            .map_or(1.0, GameRuntime::next_game_random_unit)
    }

    /// Shows a wound that an actor lives with.
    pub(crate) fn show_wound(&mut self, hurt: &ActorHurt) {
        let Some(body) = self.body_of(hurt.actor_guid) else {
            return;
        };
        if let HurtBy::Blow { weapon_flags } = hurt.by
            && weapon_flags & TAKES_HEADS != 0
            && body.flags & LOSES_HEAD != 0
        {
            let strength = self.script_runtime.as_ref().map_or(0.0, |runtime| {
                runtime.actor_current_stat_value(hurt.attacker_guid, 0)
            });
            if self.chance() * 100.0 < strength * 0.1 + hurt.damage {
                self.take_head_off(hurt, &body);
            }
        }
        if body.flags & KEEPS_WHOLE == 0 && matches!(hurt.by, HurtBy::Blow { .. } | HurtBy::Blast) {
            let health = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.actor(hurt.actor_guid))
                .map_or(0.0, |actor| f32::from_bits(actor.health_bits));
            if self.chance() * health < hurt.damage * 2.0 && body.metadata.gib_kind != 0 {
                self.throw_pieces(
                    hurt.actor_guid,
                    &[(piece_name(&body, 0), HEAD_TAG)],
                    hurt.actor_guid,
                );
            }
        }
        let lasts_ms = (hurt.damage * WOUND_MS_PER_DAMAGE) as u32;
        self.mark_body(
            hurt,
            &body,
            WOUND_SHARE,
            Some(lasts_ms).filter(|&ms| ms > 0),
        );
    }

    /// Has an actor fall, and shows what is left of it.
    pub(crate) fn show_death(&mut self, hurt: &ActorHurt) {
        // What flies off first shows together with the rest.
        self.hold_scene_changes();
        self.show_what_is_left(hurt);
        self.settle_scene_changes();
    }

    fn show_what_is_left(&mut self, hurt: &ActorHurt) {
        let actor_guid = hurt.actor_guid;
        let body = self.body_of(actor_guid);
        if let Some(body) = &body
            && body.flags & KEEPS_WHOLE == 0
            && body.metadata.gib_kind != 0
            && matches!(hurt.by, HurtBy::Blow { .. } | HurtBy::Blast)
        {
            let pieces = usize::from(hurt.damage > PIECE_DAMAGE)
                + usize::from(hurt.damage > QUICK_DEATH_DAMAGE);
            let pieces = vec![(piece_name(body, 0), HEAD_TAG); pieces];
            self.throw_pieces(actor_guid, &pieces, actor_guid);
        }
        let staked = body
            .as_ref()
            .is_some_and(|body| body.flags & THING_AF_STAKED != 0);
        let motion_mode = if hurt.by == HurtBy::Drinking {
            // The drinker has laid it down already.
            MOTION_DEATH_DRAINED
        } else {
            let motion_mode = death_motion(staked, hurt.damage, hurt.damage_type);
            self.play_actor_death_motion(actor_guid, motion_mode)
        };
        let Some(body) = body else {
            return;
        };
        if self.leave_bones(actor_guid, &body, motion_mode) {
            return;
        }
        if body.flags & BURSTS != 0
            || (body.flags & BURSTS_WHEN_HIT_HARD != 0 && hurt.damage > BURST_DAMAGE)
        {
            self.burst(actor_guid, &body);
            return;
        }
        self.mark_body(hurt, &body, DEATH_SHARE, Some(DEATH_MS));
    }

    /// Blood, or the sparks, flames or frost of a wound, on some of the bones of a body.
    fn mark_body(&mut self, hurt: &ActorHurt, body: &Body, share: f32, lasts_ms: Option<u32>) {
        let guid = hurt.actor_guid;
        // Sparks on the living last as long as their templates say.
        let sparks_ms = lasts_ms.filter(|_| hurt.killed);
        let marks: &[(&str, Option<u32>)] = match hurt.damage_type {
            DAMAGE_ELECTRIC => &[
                ("syssfx_electricdamage", sparks_ms),
                ("syssfx_electricsparks", sparks_ms),
            ],
            DAMAGE_FIRE | DAMAGE_SUN => &[("syssfx_firedamage", lasts_ms)],
            DAMAGE_COLD => &[("syssfx_colddamage", lasts_ms)],
            DAMAGE_FAITH | DAMAGE_POISON | DAMAGE_DISEASE => return,
            _ => {
                self.spill_blood(hurt, body);
                return;
            }
        };
        for bone in 1..body.bones {
            if self.chance() < share {
                for &(template_name, lasts_ms) in marks {
                    self.fasten_new_thing(guid, template_name, Some(bone), lasts_ms);
                }
            }
        }
        if matches!(hurt.damage_type, DAMAGE_FIRE | DAMAGE_SUN) {
            self.fasten_new_thing(guid, "syssfx_firedynalight", Some(0), lasts_ms);
        }
    }

    fn spill_blood(&mut self, hurt: &ActorHurt, body: &Body) {
        if body.flags & NO_BLOOD != 0 || self.bloodless() {
            return;
        }
        let bone = match hurt.by {
            _ if hurt.attacker_guid == 0 => None,
            HurtBy::Shot { at } => self.nearest_bone(hurt.actor_guid, body.bones, at),
            _ => Some(0),
        };
        self.fasten_new_thing(hurt.actor_guid, BLOOD, bone, Some(BLOOD_MS));
    }

    fn nearest_bone(&mut self, guid: i32, bones: usize, place: [f32; 3]) -> Option<usize> {
        let place = glam::Vec3::from_array(place);
        (0..bones)
            .filter_map(|bone| {
                let at = window_mat34_translation(self.bone_matrix(guid, bone)?);
                Some((bone, place.distance_squared(glam::Vec3::from_array(at))))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(bone, _)| bone)
    }

    /// Makes a thing on a bone of an actor, or where the actor stands, for a while: its own
    /// time unless told.
    fn fasten_new_thing(
        &mut self,
        actor_guid: i32,
        template_name: &str,
        bone: Option<usize>,
        lasts_ms: Option<u32>,
    ) -> Option<i32> {
        let place = bone
            .and_then(|bone| self.bone_matrix(actor_guid, bone))
            .map(window_mat34_translation);
        let runtime = self.script_runtime.as_mut()?;
        let place = place.or_else(|| runtime.thing_position(actor_guid))?;
        let turned = runtime.thing_orientation(actor_guid).unwrap_or([0.0; 3]);
        let report = runtime.spawn_unowned_nex_thing(actor_guid, template_name, place, turned);
        let guid = report.projectile_guid?;
        if let Some(lasts_ms) = lasts_ms {
            runtime.limit_thing_life(guid, lasts_ms);
        }
        let mut updates = report.render_updates;
        if let Some(bone) = bone {
            updates.extend(
                runtime
                    .fasten_thing(actor_guid, guid, bone as i32)
                    .render_updates,
            );
        }
        self.apply_script_render_updates(&updates);
        Some(guid)
    }

    fn drawn_animation(&self, guid: i32) -> Option<&re_scene::RenderModelAnimationPlan> {
        let guid = self.render_actor_thing_guid(guid)?;
        self.scene_plan
            .as_ref()?
            .drawables
            .iter()
            .filter(|drawable| drawable.thing_guid == guid)
            .find_map(|drawable| drawable.animation.as_ref())
    }

    fn model_bone_count(&self, guid: i32) -> usize {
        self.drawn_animation(guid)
            .map_or(0, |animation| animation.bones.len())
    }

    fn tagged_bone(&self, guid: i32, tag: i32) -> Option<usize> {
        self.drawn_animation(guid)?
            .tags
            .iter()
            .find(|known| known.tag_id == u32::try_from(tag).ok())
            .map(|known| known.bone_index as usize)
    }

    fn bone_matrix(&mut self, guid: i32, bone: usize) -> Option<[f32; 12]> {
        let guid = self.render_actor_thing_guid(guid)?;
        self.scene_renderer
            .as_mut()?
            .model_bone_world_matrix_for_thing_guid(guid, bone)
    }

    /// Pieces of a body fly from it, each from a tagged bone or else from any.
    pub(crate) fn throw_pieces(&mut self, guid: i32, pieces: &[(String, i32)], owner_guid: i32) {
        if self.bloodless() {
            return;
        }
        let bones = self.model_bone_count(guid);
        let now = re_core::clock::now();
        let mut updates = Vec::new();
        let mut thrown = Vec::new();
        for (template_name, tag) in pieces {
            let Ok(Some(metadata)) = self
                .render_build_cache
                .thing_template_metadata(&self.provider, template_name)
            else {
                continue;
            };
            let bone = self.tagged_bone(guid, *tag).or_else(|| {
                (bones > 0).then(|| ((self.chance() * bones as f32) as usize).min(bones - 1))
            });
            let bone = bone.and_then(|bone| self.bone_matrix(guid, bone));
            let Some(runtime) = self.script_runtime.as_mut() else {
                return;
            };
            // It starts out turned the way the bone is.
            let start = match bone {
                Some(bone) => Some((
                    window_mat34_translation(bone),
                    re_scene::thing_orientation_degrees_from_mat34(bone),
                )),
                None => runtime
                    .thing_position(guid)
                    .map(|place| (place, runtime.thing_orientation(guid).unwrap_or_default())),
            };
            let Some((place, turn)) = start else {
                continue;
            };
            let report = runtime.spawn_unowned_nex_thing(guid, template_name, place, turn);
            let Some(piece_guid) = report.projectile_guid else {
                continue;
            };
            updates.extend(report.render_updates);
            thrown.push((piece_guid, template_name, metadata, place, turn));
        }
        // All at once: each would take the scene to the graphics card again.
        self.apply_script_render_updates(&updates);
        for (piece_guid, template_name, metadata, place, turn) in thrown {
            let Some(runtime) = self.script_runtime.as_mut() else {
                return;
            };
            if metadata.move_type != 3 {
                continue;
            }
            let mut push = random_way(|| runtime.next_game_random_unit());
            push.z = push.z.abs();
            // The template tells the way as the piece is turned.
            let own = metadata.linear_velocity_bits.map(f32::from_bits);
            let own = glam::Vec3::from_array(
                re_scene::thing_transform_vector_for_orientation(turn, own).unwrap_or(own),
            );
            let velocity = (own + push * PIECE_SPEED).to_array();
            runtime.seed_thing_velocity(piece_guid, velocity);
            let Ok(Some(stats)) = self
                .render_build_cache
                .projectile_template_combat_stats(&self.provider, template_name)
            else {
                continue;
            };
            if owner_guid != 0
                && let Some(thing) = runtime.world_state.things.get_mut(&piece_guid)
            {
                thing.owner_guid = Some(owner_guid);
            }
            runtime.seed_thing_physics_flags(piece_guid, stats.physics_flags as i32);
            let source = WindowProjectileSource::from_script_template(
                owner_guid,
                template_name.clone(),
                stats,
            );
            self.track_projectile(source, piece_guid, place, velocity, push.to_array(), now);
        }
    }

    /// A body flies apart, and nothing is left of it.
    fn burst(&mut self, actor_guid: i32, body: &Body) {
        let pieces = (0..BURST_PIECES)
            .flat_map(|piece| vec![(piece_name(body, piece), 0); 2])
            .collect::<Vec<_>>();
        self.throw_pieces(actor_guid, &pieces, actor_guid);
        if let Some(runtime) = self.script_runtime.as_mut() {
            let effects = runtime.take_thing_away(actor_guid);
            self.apply_window_script_effects("burst", effects);
        }
    }

    /// A vampire's flesh turns to smoke, and its bones fall as it would have.
    fn leave_bones(&mut self, actor_guid: i32, body: &Body, motion_mode: i32) -> bool {
        if body.is_player
            || !body.vampire
            || body.bones == 0
            || body.flags & LEAVES_NO_BONES != 0
            || self.bloodless()
        {
            return false;
        }
        let template_name = format!("skeleton_{}", body.metadata.appearance);
        if !matches!(
            self.render_build_cache
                .thing_template_metadata(&self.provider, &template_name),
            Ok(Some(_))
        ) {
            return false;
        }
        // The bones have to be there to fall.
        self.release_scene_changes();
        let Some(bones_guid) =
            self.fasten_new_thing(actor_guid, &template_name, None, Some(BONES_MS))
        else {
            return false;
        };
        self.play_actor_reaction_clip(bones_guid, motion_mode);
        if let Some(runtime) = self.script_runtime.as_mut() {
            let fade = runtime.dissolve_body(actor_guid, BODY_DISSOLVES_MS);
            self.apply_script_render_updates(&[fade]);
        }
        let _ = self.consume_thing_foley_rng(actor_guid, "death_sun");
        for bone in 1..body.bones {
            if self.chance() < DEATH_SHARE {
                self.fasten_new_thing(
                    actor_guid,
                    "vampDeathSmoke",
                    Some(bone),
                    Some(DEATH_SMOKE_MS),
                );
            }
        }
        true
    }

    /// The head of an actor flies off, and blood springs from the neck. Without any blood the
    /// blow just kills.
    fn take_head_off(&mut self, hurt: &ActorHurt, body: &Body) {
        let actor_guid = hurt.actor_guid;
        let beheaded = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.actor(actor_guid))
            .is_none_or(|actor| actor.flags2 & THING_AF2_ISBEHEADED != 0);
        if beheaded {
            return;
        }
        if self.bloodless() {
            if let Some(runtime) = self.script_runtime.as_mut() {
                let effects = runtime.strike_dead(actor_guid, hurt.attacker_guid);
                self.apply_window_script_effects("struck_dead", effects);
            }
            return;
        }
        let head = format!("{}_head", body.template_name);
        if !matches!(
            self.render_build_cache
                .thing_template_metadata(&self.provider, &head),
            Ok(Some(_))
        ) {
            return;
        }
        // The head goes and the body is without it at once.
        self.hold_scene_changes();
        self.throw_pieces(actor_guid, &[(head, HEAD_TAG)], 0);
        self.release_scene_changes();
        self.show_model_variant(actor_guid, "nohead");
        self.settle_scene_changes();
        if let Some(runtime) = self.script_runtime.as_mut() {
            let effects = runtime.behead(actor_guid, hurt.attacker_guid);
            self.apply_window_script_effects("beheaded", effects);
        }
        if body.flags & NO_BLOOD == 0 {
            let neck = self.tagged_bone(actor_guid, NECK_TAG);
            self.fasten_new_thing(actor_guid, BLOOD, neck, None);
        }
    }
}

/// Any way in space, each as likely.
fn random_way(mut random: impl FnMut() -> f32) -> glam::Vec3 {
    loop {
        let way = glam::Vec3::from_array(std::array::from_fn(|_| random() * 2.0 - 1.0));
        if way.length_squared() <= 1.0 {
            return way.normalize_or_zero();
        }
    }
}

fn piece_name(body: &Body, piece: usize) -> String {
    format!("gib_{}_{piece}", body.metadata.gib_kind)
}
