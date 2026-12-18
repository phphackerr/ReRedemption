//! What the dead and the opened leave behind.
use super::*;

/// The sound a thing makes as it is put down.
const DROP_FOLEY: u32 = 0x12;
/// Takes the first spot with a floor, whatever else stands there.
const NEAR_ANY_FLOOR: i32 = 8;
/// Places and turns a thing.
const NEAR_PLACE_AND_TURN: i32 = 3;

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
        self.pending_move_near.insert(
            loot_guid,
            PendingMoveNear {
                target_guid: holder_guid,
                distance: 0.0,
                flags: NEAR_PLACE_AND_TURN | NEAR_ANY_FLOOR,
            },
        );
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ThingFoley {
                thing_guid: loot_guid,
                mode: DROP_FOLEY,
            });
        Some(loot_guid)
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
