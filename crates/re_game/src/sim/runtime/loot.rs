//! What the dead and the opened leave behind.
use super::*;

/// The sound a thing makes as it is put down.
const DROP_FOLEY: u32 = 0x12;
/// Takes the first spot with a floor, whatever else stands there.
const NEAR_ANY_FLOOR: i32 = 8;
/// Places and turns a thing.
const NEAR_PLACE_AND_TURN: i32 = 3;
/// The sound and the motion of a container as it opens.
const OPEN_FOLEY: u32 = 1;
const MOTION_OPEN: i32 = 0x79;
const OPEN_FRAMES_PER_SECOND: f32 = 30.0;
/// How long what is left of a broken container takes to fade, and when it is gone.
const REMAINS_FADE_MS: f32 = 9_000.0;
const REMAINS_GONE_MS: u32 = 10_000;

impl GameRuntime {
    /// Lets an actor who just died, or a container just opened, leave what it has to leave. It
    /// lands in the world beside the holder, for anyone to take.
    pub(crate) fn leave_loot(
        &mut self,
        holder_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> Option<i32> {
        let holder_template = self.thing_template_name(holder_guid)?;
        let class = self.scene_treasure_classes.get(&holder_guid).copied();
        let (template_name, drop) = self
            .sessions
            .first_mut()?
            .session
            .script_runtime
            .host_mut()
            .roll_drop(&holder_template, class)?;
        let charges = matches!(drop.thing_type, Some(1 | 5 | 6)).then_some(drop.item_charges);
        let loot_guid =
            self.make_thing_at(holder_guid, 0, &template_name, charges, effects, depth)?;
        self.lay_in_front_of(loot_guid, holder_guid);
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ThingFoley {
                thing_guid: loot_guid,
                mode: DROP_FOLEY,
            });
        Some(loot_guid)
    }

    /// Has a thing just made lie in front of another, or as near to that as there is a floor.
    pub(crate) fn lay_in_front_of(&mut self, thing_guid: i32, holder_guid: i32) {
        self.pending_move_near.insert(
            thing_guid,
            PendingMoveNear {
                target_guid: holder_guid,
                distance: 0.0,
                flags: NEAR_PLACE_AND_TURN | NEAR_ANY_FLOOR,
            },
        );
    }

    pub fn is_container(&self, thing_guid: i32) -> bool {
        self.thing_game_types.get(&thing_guid) == Some(&THING_TYPE_CONTAINER)
    }

    /// Hurts a container that can be broken, which breaks once nothing is left of its health.
    /// Tells the health left, none for a container that takes no harm.
    pub fn damage_container(
        &mut self,
        container_guid: i32,
        damage: f32,
    ) -> (Option<f32>, ScriptEffects) {
        let health = self.world_state.damage_container(container_guid, damage);
        let effects = if health.is_some_and(|health| health <= 0.0) {
            self.open_container(container_guid, 0)
        } else {
            ScriptEffects::default()
        };
        (health, effects)
    }

    /// Opens a container: it leaves its loot beside it, then stays open, or, if its template
    /// says what is left of it, goes and leaves that. `opener_guid` is 0 for one broken open.
    pub fn open_container(&mut self, container_guid: i32, opener_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        if self
            .world_state
            .thing(container_guid)
            .is_none_or(|thing| thing.removed || thing.is_opened_container())
        {
            return effects;
        }
        self.leave_loot(container_guid, &mut effects, 0);
        if let Some(container) = self.world_state.things.get_mut(&container_guid) {
            container.open_container();
        }
        self.add_thing_flags(container_guid, THING_FLAG_NOHIGHLIGHT);
        effects.new_world_commands += 1;
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ThingFoley {
                thing_guid: container_guid,
                mode: OPEN_FOLEY,
            });
        if self.remains_template(container_guid).is_some() {
            self.mark_thing_removed(container_guid);
            effects
                .render_updates
                .push(ScriptRenderUpdate::ParticleThingRemoved {
                    thing_guid: container_guid,
                });
            self.leave_remains(container_guid, &mut effects, 0);
        } else {
            self.play_actor_motion_set_mode(
                container_guid,
                MOTION_OPEN,
                false,
                OPEN_FRAMES_PER_SECOND,
            );
            effects
                .render_updates
                .push(ScriptRenderUpdate::ModelMotionSetMode {
                    thing_guid: container_guid,
                    motion_set_mode: MOTION_OPEN,
                    motion: false,
                    speed_bits: OPEN_FRAMES_PER_SECOND.to_bits(),
                });
        }
        self.dispatch_thing_destroyed(container_guid, opener_guid, &mut effects, 0);
        effects
    }

    /// The template of what is left of a thing once it goes.
    fn remains_template(&self, thing_guid: i32) -> Option<String> {
        let template_name = self.thing_template_name(thing_guid)?;
        let host = self.sessions.first()?.session.script_runtime.host();
        host.template_metadata(&template_name)?
            .remains_template_name()
            .map(str::to_owned)
    }

    /// Puts what is left of a thing that just went in its place: an explosion, or pieces that
    /// soon fade.
    pub(crate) fn leave_remains(
        &mut self,
        thing_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> Option<i32> {
        let template_name = self.remains_template(thing_guid)?;
        let explodes = self
            .sessions
            .first()?
            .session
            .script_runtime
            .host()
            .template_metadata(&template_name)?
            .thing_type
            == Some(THING_TYPE_EXPLOSION);
        let owner_guid = if explodes { thing_guid } else { 0 };
        let remains_guid =
            self.make_thing_at(thing_guid, owner_guid, &template_name, None, effects, depth)?;
        if !explodes {
            self.let_thing_go(
                remains_guid,
                REMAINS_FADE_MS,
                REMAINS_GONE_MS,
                re_core::clock::now(),
            );
        }
        Some(remains_guid)
    }

    /// A closed container a player can open by hand, as something to click on.
    pub(crate) fn openable_container(&self, container_guid: i32) -> Option<Interactable> {
        let container = self.world_state.thing(container_guid)?;
        if !self.is_container(container_guid)
            || container.removed
            || container.is_opened_container()
            || container.is_breakable_container()
        {
            return None;
        }
        self.thing_to_click(container_guid, BTreeSet::new())
    }

    /// Anything else a player uses by clicking on it: a prop, or an actor to talk to. Its own
    /// scripts and any that took hold of it hear of the click; without one the player only
    /// walks up to it.
    pub(crate) fn usable_thing(&self, thing_guid: i32) -> Option<Interactable> {
        let game_type = *self.thing_game_types.get(&thing_guid)?;
        let usable = !self.is_container(thing_guid)
            && self.world_state.thing(thing_guid)?.in_world
            && self.rollover_default_action(self.current_player_guid(), thing_guid, game_type)
                == Some(RolloverAction::Use);
        usable.then(|| self.thing_to_click(thing_guid, ["clicked".to_owned()].into()))?
    }

    fn thing_to_click(&self, thing_guid: i32, callbacks: BTreeSet<String>) -> Option<Interactable> {
        let (session_index, thing_index) = self
            .thing_render_position(thing_guid)
            .map_or((0, 0), |(session_index, _, thing_index, _)| {
                (session_index, thing_index)
            });
        Some(Interactable {
            session_index,
            scene_path: self
                .sessions
                .get(session_index)
                .map(|session| session.scene_path.clone())
                .unwrap_or_default(),
            thing_handle: u32::try_from(thing_guid).ok()?,
            thing_index,
            class_names: Vec::new(),
            callbacks,
            position: self.thing_position(thing_guid)?,
            trigger_bounds: None,
            region_volume: None,
        })
    }

    /// A container still closed that has to be broken, as something to strike.
    pub(crate) fn container_attack_target(
        &self,
        container_guid: i32,
        reference_position: [f32; 3],
    ) -> Option<CombatTarget> {
        let container = self
            .world_state
            .thing(container_guid)
            .filter(|thing| thing.is_breakable_container())?;
        let position = self.thing_position(container_guid)?;
        Some(CombatTarget {
            actor_guid: container_guid,
            thing_handle: u32::try_from(container_guid).ok()?,
            thing_index: self
                .thing_render_position(container_guid)
                .map_or(0, |(_, _, thing_index, _)| thing_index),
            position,
            distance: interaction_distance(reference_position, position),
            health: f32::from_bits(container.container_health_bits),
            flags: 0,
        })
    }

    /// Makes a thing of a template where another stands, turned as it is.
    fn make_thing_at(
        &mut self,
        place_guid: i32,
        owner_guid: i32,
        template_name: &str,
        charges: Option<i32>,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> Option<i32> {
        let position = self.thing_position(place_guid)?;
        let orientation = self.thing_orientation(place_guid).unwrap_or([0.0; 3]);
        let host = self.sessions.first_mut()?.session.script_runtime.host_mut();
        let thing_guid = if owner_guid == 0 {
            host.spawn_unowned_thing_from_template(template_name)
        } else {
            host.spawn_thing_from_template(owner_guid, template_name)
        }?;
        // Every scene layer has to know where the thing is and how much of it there is before
        // its scripts hear that it was made.
        self.seed_thing_position(thing_guid, position);
        self.seed_thing_orientation(thing_guid, orientation);
        if let Some(charges) = charges {
            for session in &mut self.sessions {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_item_charges(thing_guid, charges);
            }
        }
        self.collect_new_world_command_effects(0, effects, depth);
        if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
            thing.position_bits = Some(position.map(f32::to_bits));
            thing.orientation_bits = Some(orientation.map(f32::to_bits));
            if let Some(charges) = charges {
                thing.item_charges = charges;
            }
        }
        Some(thing_guid)
    }
}
