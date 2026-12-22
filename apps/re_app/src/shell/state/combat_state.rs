//! In-flight combat presentation state.

use super::*;

#[derive(Debug, Clone, Default)]
pub(crate) struct WindowCombatState {
    pub(crate) last_actor_attacks: BTreeMap<i32, Instant>,
    pub(crate) action_recovery_until: BTreeMap<i32, Instant>,
    pub(crate) pending_attacks: BTreeMap<i32, WindowPendingCombatAttack>,
    /// The controlled player whose ordered attack has been swung: the order is good for one
    /// attack, and ends once the player has recovered from it.
    pub(crate) swung_player: Option<i32>,
    /// The controlled player's attack that goes on for as long as a mouse button is held.
    pub(crate) automatic_fire: Option<WindowAutomaticFire>,
    /// Whom each companion that has settled on a strike is to strike as soon as it can.
    pub(crate) settled_strikes: BTreeMap<i32, i32>,
    pub(crate) active_projectiles: Vec<WindowActiveProjectile>,
    pub(crate) active_explosions: Vec<WindowActiveExplosion>,
    pub(crate) active_nex_things: Vec<WindowActiveNexThing>,
    pub(crate) pending_motion_restores: Vec<WindowPendingMotionRestore>,
    pub(crate) actor_idles: BTreeMap<i32, WindowActorIdle>,
    /// The actions scripts put on models, by rendered thing.
    pub(crate) shown_actions: BTreeMap<u32, WindowShownAction>,
    pub(crate) attack_sequence: u64,
    /// When each actor last flinched from a wound: for a while after, new ones go unvoiced.
    pub(crate) actor_flinched_at: BTreeMap<i32, Instant>,
    /// When each flinching actor's clip ends and it may act again.
    pub(crate) flinch_ends_at: BTreeMap<i32, Instant>,
    /// Until when each actor is taken up by a throw, as the thrower or the thrown: no wound
    /// makes it flinch meanwhile.
    pub(crate) throw_ends_at: BTreeMap<i32, Instant>,
    /// The shot a weapon attack is launching right now. Its fire event reaches the script
    /// projectile handler too, which must leave the flight to the attack.
    pub(crate) launching_projectile_guid: Option<i32>,
    /// Those on their way to drink from someone, and those drinking.
    pub(crate) feed_chases: BTreeMap<i32, WindowFeedChase>,
    pub(crate) feedings: BTreeMap<i32, WindowFeeding>,
    /// What the feed bar sounds like right now.
    pub(crate) feed_bar_sound: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowPendingMotionRestore {
    pub(crate) actor_guid: i32,
    pub(crate) restore_at: Instant,
    /// Set while an attack clip plays on past its last blow: a motion played meanwhile
    /// waits for the clip to end.
    pub(crate) attack_follow_through: bool,
    /// The motion to start once the clip ends, in place of the actor's default one.
    pub(crate) pending_motion: Option<(i32, f32)>,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowMotionModeResolution {
    pub(crate) motion_set_mode: i32,
    pub(crate) mode_name: String,
    pub(crate) motion_set_name: String,
    pub(crate) entry_mode: String,
    pub(crate) animation_name: String,
    /// The motion set entry's flags.
    pub(crate) flags: u32,
}

impl WindowMotionModeResolution {
    /// Whether the clip starts over when it ends: unless its entry says to stop or to pause on
    /// the last frame, it does, on either channel.
    pub(crate) fn loops(&self) -> bool {
        self.flags & (re_formats::MOTION_NO_LOOP | re_formats::MOTION_END_PAUSE) == 0
    }
}

#[derive(Debug, Clone)]
pub(crate) struct WindowPendingCombatAttack {
    pub(crate) started_at: Instant,
    pub(crate) release_at: Instant,
    pub(crate) source: WindowPendingCombatSource,
    /// When the clip's later blows land, after the one at `release_at`.
    pub(crate) later_contacts: Vec<Instant>,
    /// When the attack clip ends, if it is known.
    pub(crate) clip_ends_at: Option<Instant>,
}

/// An attack whose clip goes back and fires again until the mouse button is let go. The times
/// are those within the clip.
#[derive(Debug, Clone)]
pub(crate) struct WindowAutomaticFire {
    /// Whom the attack was ordered at, or zero for a spot on the ground.
    pub(crate) target_guid: i32,
    pub(crate) source: PlayerCombatSource,
    /// When the clip would have begun, had it played straight to where it is now.
    pub(crate) clip_began_at: Instant,
    pub(crate) goes_back_to: Duration,
    pub(crate) goes_back_from: Duration,
    pub(crate) blows: Vec<Duration>,
    pub(crate) clip_duration: Option<Duration>,
}

#[derive(Debug, Clone)]
pub(crate) enum WindowPendingCombatSource {
    Player(PlayerCombatSource),
    Npc(NpcCombatSource),
}

#[derive(Debug, Clone)]
pub(crate) struct WindowActiveProjectile {
    pub(crate) fired_at: Instant,
    pub(crate) projectile_guid: i32,
    pub(crate) source: WindowProjectileSource,
    pub(crate) position: [f32; 3],
    pub(crate) velocity: [f32; 3],
    pub(crate) physics_resting: bool,
    pub(crate) traveled_distance: f32,
    pub(crate) max_distance: Option<f32>,
    pub(crate) expires_at: Option<Instant>,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowActiveExplosion {
    pub(crate) explosion_guid: i32,
    pub(crate) source_guid: i32,
    pub(crate) position: [f32; 3],
    pub(crate) flags: u32,
    pub(crate) started_at: Instant,
    pub(crate) events: Vec<re_formats::ExplosionEvent>,
    /// What its marks on the walls look like.
    pub(crate) mark_material: Option<String>,
    pub(crate) next_event_index: usize,
    pub(crate) min_damage: f32,
    pub(crate) max_damage: f32,
    pub(crate) damage_type: i32,
    pub(crate) damage_radius: f32,
    pub(crate) damage_pulse_ms: i32,
    pub(crate) next_damage_at: Option<Instant>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowActiveNexThing {
    pub(crate) thing_guid: i32,
    pub(crate) expires_at: Instant,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowPlayerProjectileSource {
    pub(crate) player_guid: i32,
    pub(crate) damage: f32,
    pub(crate) damage_type: i32,
    pub(crate) projectile_template_name: Option<String>,
    pub(crate) muzzle_flash_template_name: Option<String>,
    pub(crate) projectile_speed: Option<f32>,
    pub(crate) projectile_velocity: Option<[f32; 3]>,
    pub(crate) projectile_flags: u32,
    pub(crate) projectile_explosion_template: Option<String>,
    pub(crate) projectile_lifetime_ms: Option<i32>,
    pub(crate) projectile_max_distance: Option<f32>,
    pub(crate) projectile_physics_flags: u32,
    pub(crate) projectile_restitution: f32,
    pub(crate) projectile_gravity: f32,
    pub(crate) projectile_world_effect: Option<String>,
    pub(crate) weapon_template_name: Option<String>,
    pub(crate) weapon_script_class_name: Option<String>,
    pub(crate) weapon_attack_mode: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowNpcProjectileSource {
    pub(crate) actor_guid: i32,
    pub(crate) damage: f32,
    pub(crate) damage_type: i32,
    pub(crate) projectile_template_name: Option<String>,
    pub(crate) muzzle_flash_template_name: Option<String>,
    pub(crate) projectile_speed: Option<f32>,
    pub(crate) projectile_velocity: Option<[f32; 3]>,
    pub(crate) projectile_flags: u32,
    pub(crate) projectile_explosion_template: Option<String>,
    pub(crate) projectile_lifetime_ms: Option<i32>,
    pub(crate) projectile_max_distance: Option<f32>,
    pub(crate) projectile_physics_flags: u32,
    pub(crate) projectile_restitution: f32,
    pub(crate) projectile_gravity: f32,
    pub(crate) projectile_world_effect: Option<String>,
    pub(crate) weapon_template_name: Option<String>,
    pub(crate) weapon_script_class_name: Option<String>,
    pub(crate) weapon_attack_mode: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowScriptProjectileSource {
    pub(crate) owner_guid: i32,
    pub(crate) damage: f32,
    pub(crate) damage_type: i32,
    pub(crate) projectile_template_name: Option<String>,
    pub(crate) projectile_speed: Option<f32>,
    pub(crate) projectile_velocity: Option<[f32; 3]>,
    pub(crate) projectile_flags: u32,
    pub(crate) projectile_explosion_template: Option<String>,
    pub(crate) projectile_lifetime_ms: Option<i32>,
    pub(crate) projectile_max_distance: Option<f32>,
    pub(crate) projectile_physics_flags: u32,
    pub(crate) projectile_restitution: f32,
    pub(crate) projectile_gravity: f32,
    pub(crate) projectile_world_effect: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum WindowProjectileSource {
    Player(WindowPlayerProjectileSource),
    Npc(WindowNpcProjectileSource),
    Script(WindowScriptProjectileSource),
}

pub(crate) const MOTIONTAG_WEAPON: u32 = 26;

pub(crate) const MOTIONTAG_USER0: u32 = 34;

pub(crate) fn animation_has_motion_tag(
    animation: &re_scene::RenderModelAnimationPlan,
    motion_tag: u32,
) -> bool {
    animation.tags.iter().any(|tag| {
        tag.tag_id == Some(motion_tag)
            || (motion_tag == MOTIONTAG_WEAPON && tag.name.eq_ignore_ascii_case("weapon"))
            || (motion_tag == MOTIONTAG_USER0 && tag.name.eq_ignore_ascii_case("user0"))
    })
}

/// When an actor standing about next weighs playing an idle, and the idle it plays.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WindowActorIdle {
    /// None until the first weighing, which comes at once.
    pub(crate) next_check_at: Option<Instant>,
    /// The idle the actor plays or waits to play, and on which rendered thing.
    pub(crate) playing: Option<WindowPlayingIdle>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowPlayingIdle {
    pub(crate) render_guid: u32,
    pub(crate) motion_mode: i32,
    /// When it has run through; none while it waits under an action to start.
    pub(crate) ends_at: Option<Instant>,
}
