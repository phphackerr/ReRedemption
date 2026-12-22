//! Gameplay constants: thing/actor flags, AI modes, effect types, motions and tuning values.

use super::*;

pub(crate) const SCREEN_INTERACTION_RADIUS_PX: f32 = 42.0;

/// The least health an actor lives with: below it, it is dead and takes no more damage.
pub const ACTOR_LEAST_LIVING_HEALTH: f32 = 1.0;

pub(crate) const SCREEN_ITEM_RADIUS_PX: f32 = 36.0;

pub(crate) const ACTOR_PICK_RAY_MAX_DISTANCE: f32 = 4096.0;

pub const MOVE_STOP_RADIUS: f32 = 18.0;

/// How close the edges of a user's and a thing's collide shapes must come, across the floor,
/// for the thing to be used.
pub const USE_REACH: f32 = 75.0;

/// While walking up to use a thing, how often the user checks whether it is in reach.
pub const USE_REACH_CHECK_MS: u64 = 250;

/// The floor under a point is looked for from this far above it ...
pub(crate) const USE_FLOOR_PROBE_RISE: f32 = 50.0;

/// ... down this far.
pub(crate) const USE_FLOOR_PROBE_DEPTH: f32 = 140.0;

/// Beyond both collide radii, how far back from a thing with no floor under it the user
/// tries to stand.
pub(crate) const USE_APPROACH_CLEARANCE: f32 = 45.0;

pub(crate) const CONV_XFLAG_WANTFEEDBACK: i32 = 0x4;

pub(crate) const CONV_XFLAG_ALLOWABORT: i32 = 0x8;

pub(crate) const CONV_XFLAG_NOSKIP: i32 = 0x10;

pub(crate) const CONV_XFLAG_NOTALKLISTEN: i32 = 0x20;

pub(crate) const CONV_XFLAG_STOPACTORS: i32 = 0x100;

pub(crate) const CONV_XFLAG_NOREMOVEWEAPONS: i32 = 0x200;

pub(crate) const CONV_XFLAG_NORESTOREWEAPONS: i32 = 0x400;

pub(crate) const PLAYER_ATTACK_DAMAGE: f32 = 10.0;

pub(crate) const PLAYER_ATTACK_RANGE: f32 = 132.0;

pub(crate) const PLAYER_ATTACK_COOLDOWN: Duration = Duration::from_millis(900);

pub(crate) const NPC_ATTACK_DAMAGE: f32 = 7.0;

pub(crate) const NPC_ATTACK_RANGE: f32 = 128.0;

pub(crate) const NPC_ATTACK_COOLDOWN: Duration = Duration::from_millis(1250);

pub const NPC_CHASE_SPEED: f32 = 120.0;

/// How fast an actor a script sends somewhere walks when the script names no speed.
pub(crate) const SEND_TO_POS_DEFAULT_SPEED: f32 = 150.0;

pub(crate) const NPC_NAV_REPATH_DISTANCE: f32 = 64.0;

pub(crate) const NPC_NAV_WAYPOINT_REACHED: f32 = 18.0;

pub(crate) const NPC_DAMAGE_ALERT_RADIUS: f32 = 2000.0;

/// How far off guards join the fight of another.
pub(crate) const FIGHT_ALERT_RADIUS: f32 = 500.0;

/// How far off an enemy counts who is on its side and who is against it.
pub(crate) const ODDS_RADIUS: f32 = 512.0;

pub(crate) const NPC_AFRAID_ALERT_RADIUS: f32 = 1500.0;

/// How far off others notice someone being drunk from.
pub(crate) const FEED_ALERT_RADIUS: f32 = 2000.0;

/// How often a frightened actor decides what to do.
pub(crate) const AFRAID_DECISION_INTERVAL: Duration = Duration::from_millis(400);

/// How soon a frightened actor that found no ground to run to looks again.
pub(crate) const AFRAID_RETRY_INTERVAL: Duration = Duration::from_millis(30);

pub(crate) const THING_AF_INVUL: i32 = 0x0000_0001;

pub(crate) const THING_AF_INVULTOPHYSICAL: i32 = 0x0000_0002;

pub(crate) const THING_AF_AIPAUSED: i32 = 0x0000_0004;

/// The actor is not to be drunk from.
pub const THING_AF_NOFEED: i32 = 0x0000_0008;

/// The actor does not bleed, so losing blood does not kill it.
pub(crate) const THING_AF_NOBLEED: i32 = 0x0000_0010;

/// The actor drinks twice as fast as others.
pub(crate) const THING_AF_FASTDRINKER: i32 = 0x0000_0800;

/// Killing the actor costs its killer humanity.
pub(crate) const THING_AF_HUMANITYLOSS: i32 = 0x0000_4000;

/// The actor's humanity changes with what it does.
pub(crate) const THING_AF_HUMANITYTRACK: i32 = 0x0000_8000;

/// The actor is a ghost that nothing holds.
pub(crate) const THING_AF_ETHEREAL: i32 = 0x0002_0000;

pub(crate) const ACTOR_STAT_WITS: i32 = 5;

pub(crate) const ACTOR_STAT_BLOOD: i32 = 6;

pub const ACTOR_STAT_HUMANITY: i32 = 7;

/// How much of the blood it drinks an actor can use.
pub(crate) const ACTOR_STAT_BLOOD_RATING: i32 = 15;

pub(crate) const ACTOR_STAT_MAX_BLOOD: i32 = 16;

pub const ACTOR_KIND_VAMPIRE: u8 = 0;

pub(crate) const ACTOR_KIND_GHOUL: u8 = 1;

/// The kind of actor a mortal human is.
pub(crate) const ACTOR_KIND_HUMAN: u8 = 2;

pub const THING_AF_TALKTO: i32 = 0x0000_0080;

pub(crate) const THING_AF_PICKUP: i32 = 0x0000_0100;

pub const THING_AF_STAKED: i32 = 0x0000_0200;

pub(crate) const THING_AF_STARTHIDDEN: i32 = 0x0010_0000;

pub const THING_FLAG_NOHIGHLIGHT: i32 = 0x0000_0040;

pub const THING_FLAG_DISABLECOLLIDE: i32 = 0x0000_0200;

pub(crate) const THING_FLAG_SECRET: i32 = 0x0001_0000;

pub(crate) const THING_FLAG_TOPSECRET: i32 = 0x0002_0000;

pub(crate) const THING_FLAG_BLOCKSELECT: i32 = 0x0008_0000;

pub const THING_FLAG_REMOVE: i32 = 0x0100_0000;

#[allow(dead_code)]
pub(crate) const PROJECTILE_FLAG_STAKING: u32 = 0x0000_0080;

pub const THING_TYPE_ACTOR: u32 = 0;

pub const THING_TYPE_ITEM: u32 = 1;

pub const THING_TYPE_PROP: u32 = 2;

pub const THING_TYPE_PROJECTILE: u32 = 4;

pub const THING_TYPE_WEAPON: u32 = 5;

pub const THING_TYPE_ARMOR: u32 = 6;

pub const THING_TYPE_PLAYER: u32 = 7;

pub const THING_TYPE_CONTAINER: u32 = 8;

// Disciplines accept held items whose category field (modifier 0x14) is 0x0B.
pub const ITEM_CATEGORY_DISCIPLINE_CARRIER: u32 = 0x0b;

pub const THING_COLLIDE_NONE: i32 = 0;

pub const THING_COLLIDE_SPHERE: i32 = 1;

pub const THING_COLLIDE_CYL: i32 = 2;

pub const THING_COLLIDE_BBOX: i32 = 3;

pub(crate) const THING_FLAG_PROXIMITYTRIGGER: i32 = 0x0000_0400;

// Used for the per-player status-bar party checkbox. Roster membership is the
// primary flag word's bit 0x20000000, so this belongs to the secondary flag word.
pub const THING_AF2_PARTY_ACTIVE: i32 = 0x0000_1000;

pub const THING_AF_NEUTRAL: i32 = 0x0004_0000;

/// The actor stays where the loss of its target leaves it.
pub(crate) const THING_AF_AINORETURNHOME: i32 = 0x0008_0000;

pub const THING_AF_DEAD: i32 = 0x1000_0000;

pub const THING_AF_INPARTY: i32 = 0x2000_0000;

pub(crate) const COMBAT_ACTOR_NO_COMBAT_ACTIONS_FLAG: i32 = 0x0002_0000;

pub const COMBAT_ACTOR_ACTION_LOCKED_FLAG2: i32 = 0x0000_0080;

// The AI mode dispatcher is skipped entirely when this secondary actor bit is
// set, before the per-mode update is selected.
pub const AI_ACTOR_DISPATCH_BLOCKED_FLAG2: i32 = 0x0000_0008;

/// The actor shows open hands in place of its fists, as players do while they talk.
pub const ACTOR_OPEN_HANDS_FLAG2: i32 = 0x0000_0010;

pub(crate) const COMBAT_TARGET_REJECT_ATTACK_FLAG: i32 = 0x0100_0000;

pub(crate) const COMBAT_TARGET_INACTIVE_MASK: i32 = 0x1004_0080;

pub const THING_RENDERFLAG_DONTRENDER: i32 = 0x0000_0002;

pub const ITEM_FLAG_BEINGWORN: i32 = 0x0020_0000;

pub(crate) const AIMAIN_FLAG_PAUSED: i32 = 0x0000_0001;

// Mode dispatch only runs when `(ai_global_flags & 5) == 0`.
// Bit 0x04 is controlled independently of the per-actor flags, so keep the
// exact dispatcher mask.
pub(crate) const AIMAIN_DISPATCH_BLOCK_MASK: i32 = 0x0000_0005;

pub(crate) const AIMAIN_FLAG_NOPEDWANDER: i32 = 0x0000_2000;

pub(crate) const AIMAIN_FLAG_NOPEDFLY: i32 = 0x0000_4000;

pub(crate) const AIMAIN_FLAG_NOENEMYSEARCH: i32 = 0x0000_8000;

// Event-driven target/mode promotion is gated on bit 0x10000.
pub(crate) const AIMAIN_FLAG_BLOCK_EVENT_REACTION: i32 = 0x0001_0000;

pub(crate) const AIMAIN_FLAG_NOENEMYCOMBAT: i32 = 0x0004_0000;

pub(crate) const AIMAIN_FLAG_NOPARTYCOMBAT: i32 = 0x0008_0000;

/// Enemies use no disciplines in a fight.
pub(crate) const AIMAIN_FLAG_NOENEMYCAST: i32 = 0x0010_0000;

pub(crate) const AIMAIN_FLAG_NOENEMYCASTHEAL: i32 = 0x0040_0000;

pub(crate) const AIMAIN_FLAG_NOENEMYCASTBUFF: i32 = 0x0100_0000;

pub(crate) const AIMAIN_FLAG_NOENEMYCASTDAMAGE: i32 = 0x0400_0000;

pub(crate) const AIMAIN_FLAG_NOENEMYCASTOTHER: i32 = 0x1000_0000;

/// Companions use no disciplines in a fight.
pub(crate) const AIMAIN_FLAG_NOPARTYCAST: i32 = 0x0020_0000;

pub(crate) const AIMAIN_FLAG_NOPARTYCASTHEAL: i32 = 0x0080_0000;

pub(crate) const AIMAIN_FLAG_NOPARTYCASTBUFF: i32 = 0x0200_0000;

pub(crate) const AIMAIN_FLAG_NOPARTYCASTDAMAGE: i32 = 0x0800_0000;

pub(crate) const AIMAIN_FLAG_NOPARTYCASTOTHER: i32 = 0x2000_0000;

/// Companions use none but the disciplines in their quick slots.
pub(crate) const AIMAIN_FLAG_PARTYQUICKDISCIPLINES: i32 = 0x0000_0100;

/// Companions use none but the items on their belts.
pub(crate) const AIMAIN_FLAG_PARTYQUICKITEMS: i32 = 0x0000_0200;

/// The blood a companion keeps when it strengthens itself.
pub(crate) const COMPANION_BLOOD_RESERVE: f32 = 30.0;

/// Stands for the place among a scene's things of one made in play, which has none.
pub(crate) const MADE_THING_INDEX: usize = usize::MAX;
pub const AI_MODE_RAW_PARTY: i32 = 1;

pub(crate) const AI_MODE_RAW_PET: i32 = 2;

pub const AI_MODE_RAW_ENEMY: i32 = 3;

pub const AI_MODE_RAW_ENEMYSEARCH: i32 = 4;

pub const AI_MODE_RAW_PEDWANDER: i32 = 7;

pub const AI_MODE_RAW_PEDFLY: i32 = 8;

pub const AI_MODE_RAW_FRENZIED: i32 = 9;

pub const AI_MODE_RAW_MESMERIZED: i32 = 10;

pub const AI_MODE_RAW_DAZED: i32 = 0x0b;

pub const AI_MODE_RAW_AFRAID: i32 = 0x0c;

pub const AI_MODE_RAW_POSSESSING: i32 = 0x0d;

pub const AI_MODE_RAW_MAJESTY: i32 = 0x0e;

// The AI mode dispatcher intentionally has no case for 0x0f.
// DONOTHING/STATIC is event/action driven rather than a periodic AI update mode.
pub const AI_MODE_RAW_DONOTHING: i32 = 0x0f;

pub(crate) const AI_MODE_RAW_GUARD: i32 = 0x10;

pub const DISCIPLINE_TARGET_AREA: u32 = 0x02;

pub const DISCIPLINE_TARGET_INVENTORY: u32 = 0x04;

pub const DISCIPLINE_TARGET_ENEMY: u32 = 0x08;

pub const DISCIPLINE_TARGET_FRIENDLY: u32 = 0x10;

pub(crate) const DISCIPLINE_TARGET_DEAD: u32 = 0x40;

pub const DISCIPLINE_TARGET_HEAD: u32 = 0x80;

pub(crate) const EFFECT_TYPE_HIDE: u32 = 19;

pub(crate) const EFFECT_TYPE_SENSE: u32 = 20;

pub(crate) const EFFECT_TYPE_XOFFENSE: u32 = 11;

pub(crate) const EFFECT_TYPE_XDEFENSE: u32 = 12;

pub(crate) const EFFECT_TYPE_XDAMAGE: u32 = 13;

pub(crate) const EFFECT_TYPE_XSOAK: u32 = 14;

pub(crate) const EFFECT_TYPE_POTENCE: u32 = 15;

pub(crate) const EFFECT_TYPE_FORTITUDE: u32 = 16;

pub(crate) const EFFECT_TYPE_STAKEPROT: u32 = 21;

pub(crate) const EFFECT_TYPE_MOVESPEED: u32 = 0x11;

pub(crate) const EFFECT_TYPE_ATTACKSPEED: u32 = 0x12;

pub(crate) const EFFECT_TYPE_WANTED: u32 = 22;

pub const EFFECT_TYPE_TEAMFRIENDLY: u32 = 35;

pub(crate) const EFFECT_TYPE_FEEDPROT: u32 = 34;

pub(crate) const WANTED_DURATION: Duration = Duration::from_millis(120_000);

pub const MOTION_WALK: i32 = 1;

pub const MOTION_RUN: i32 = 17;

pub const MOTION_STAND: i32 = 33;

/// The idle an actor standing about plays now and then, with the weapon it carries added.
pub const MOTION_IDLE: i32 = 49;

pub(crate) const MOTION_TALK: i32 = 117;

pub(crate) const MOTION_LISTEN: i32 = 118;

pub const MOTION_LIMP: i32 = 195;

pub const MOTION_CLAW: i32 = 65;

pub const MOTION_SWORDSLASH: i32 = 66;

pub const COMBAT_MOTION_SPEED: f32 = 1.0;

pub(crate) const ENEMY_SEARCH_INTERVAL: Duration = Duration::from_millis(500);

/// How long an enemy waits to see whether it may search again.
pub(crate) const ENEMY_SEARCH_DISABLED_INTERVAL: Duration = Duration::from_millis(1000);

/// How soon an enemy thinks again after using an item.
pub const AFTER_ITEM_INTERVAL: Duration = Duration::from_millis(500);

/// An enemy without a target goes back to its place from farther than this.
pub(crate) const HOME_REACH: f32 = 40.0;

/// An enemy that has not struck its target for so long looks for another.
pub(crate) const UNSTRUCK_TARGET_TIME: Duration = Duration::from_millis(6000);

pub const DAMAGE_TYPE_NORMAL: i32 = 0;

pub(crate) const DAMAGE_TYPE_LETHAL: i32 = 1;

pub(crate) const DAMAGE_TYPE_AGGRAVATED: i32 = 2;

pub(crate) const ACTOR_PICK_RADIUS_MIN: f32 = 24.0;

pub(crate) const ACTOR_PICK_RADIUS_MAX: f32 = 96.0;

pub(crate) const ACTOR_PICK_HEIGHT_MIN: f32 = 96.0;

pub const PLAYER_VISUAL_THING_GUID: u32 = 9_999_000;

#[allow(dead_code)]
pub const PROJECTILE_FLAG_BULLET: u32 = 0x0000_0200;

pub const PLAYER_VISUAL_YAW_OFFSET_DEGREES: f32 = 90.0;

pub const ATTACK_APPROACH_RADIUS: f32 = 132.0;

pub const PLAYER_MAX_HEALTH: f32 = 100.0;

pub const THING_AF_NODISC: i32 = 0x0040_0000;

pub const THING_AF_NOSHAPEDISC: i32 = 0x0080_0000;

pub const THING_AF2_ISBEHEADED: i32 = 0x0000_0001;

// Weapon-fired projectiles carry this common thing flag. Removal uses it to
// suppress the generic network remove message for objects created by the
// attack packet.
pub const THING_FLAG_SUPPRESS_NETWORK_REMOVE: i32 = 0x0000_0100;

pub const THING_FLAG_BLOCKS_EXPLOSION_LOS: i32 = 0x0000_4000;

/// Hides whoever stands behind the thing.
pub(crate) const THING_FLAG_BLOCKS_SIGHT: i32 = 0x0000_2000;

#[allow(dead_code)]
pub const PROJECTILE_FLAG_EXPLODE_ON_TIMER: u32 = 0x0000_0001;

#[allow(dead_code)]
pub const PROJECTILE_FLAG_EXPLODE_ON_THING: u32 = 0x0000_0002;

#[allow(dead_code)]
pub const PROJECTILE_FLAG_EXPLODE_ON_WALL: u32 = 0x0000_0004;

// The Codex API exposes this bit and shipped templates set it, but projectile
// callbacks never test it. Surface handling is keyed only by 0x04.
#[allow(dead_code)]
pub(crate) const PROJECTILE_FLAG_EXPLODE_ON_FLOOR: u32 = 0x0000_0008;

#[allow(dead_code)]
pub const PROJECTILE_FLAG_EXPLODE_ON_DAMAGE: u32 = 0x0000_0010;

pub const PROJECTILE_FLAG_INSTANT_FIRE: u32 = 0x0000_0020;

// PROJ_SILVER and PROJ_CANDODGE are present in the shipped Codex API, but no
// runtime behavior beyond the raw Get/Set projectile-flags bindings depends on
// them, so do not infer behavior from their names.
#[allow(dead_code)]
pub(crate) const PROJECTILE_FLAG_SILVER: u32 = 0x0000_0040;

#[allow(dead_code)]
pub(crate) const PROJECTILE_FLAG_CAN_DODGE: u32 = 0x0000_0100;

pub const EXPLOSION_FLAG_SKIP_SOURCE: u32 = 0x0000_0001;

pub const EXPLOSION_FLAG_SKIP_ALLIES: u32 = 0x0000_0002;

pub const EXPLOSION_FLAG_SKIP_PLAYERS: u32 = 0x0000_0004;

pub const EXPLOSION_FLAG_SKIP_ACTORS: u32 = 0x0000_0008;

pub const EXPLOSION_FLAG_SKIP_CONTAINERS: u32 = 0x0000_0010;

pub const EXPLOSION_FLAG_SKIP_PROJECTILES: u32 = 0x0000_0020;

pub const EXPLOSION_FLAG_SKIP_PROPS: u32 = 0x0000_0040;

pub const THING_TYPE_EXPLOSION: u32 = 10;

pub const AI_MODE_RAW_ASLEEP: i32 = 5;

pub const AI_MODE_RAW_NEUTRAL: i32 = 6;

pub const AI_MODE_RAW_STATIC: i32 = AI_MODE_RAW_DONOTHING;

pub const DISCIPLINE_TARGET_NONE: u32 = 0x01;

// Discipline entry flag 0x8000 pairs with THING_AF_NOSHAPEDISC.
pub const DISCIPLINE_FLAG_CHANGES_SHAPE: u32 = 0x8000;

pub const DISCIPLINE_FLAG_AI_ALERT: u32 = 0x0001_0000;

pub const DISCIPLINE_ACTOR_TARGET_MASK: u32 =
    DISCIPLINE_TARGET_ENEMY | DISCIPLINE_TARGET_FRIENDLY | DISCIPLINE_TARGET_DEAD;
pub const DISCIPLINE_TARGET_REQUIRED_MASK: u32 = 0xdc;

pub const MOTION_HURT: i32 = 221;

pub const MOTION_DEATHQUICK: i32 = 121;
pub const MOTION_DEATHSLOW: i32 = 122;
pub const MOTION_DEATHSUNLIGHT: i32 = 124;
pub const MOTION_DEATHSTAKED: i32 = 125;
