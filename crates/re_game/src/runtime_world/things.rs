//! Thing state: transforms, attachments, visuals and sounds.

use super::*;

pub(crate) const THING_AF_DEAD: i32 = 0x1000_0000;

pub(crate) fn merge_runtime_thing_kind(
    old_kind: RuntimeThingKind,
    new_kind: RuntimeThingKind,
) -> RuntimeThingKind {
    match (old_kind, new_kind) {
        (RuntimeThingKind::Player, _) | (_, RuntimeThingKind::Player) => RuntimeThingKind::Player,
        (RuntimeThingKind::Weapon, _) | (_, RuntimeThingKind::Weapon) => RuntimeThingKind::Weapon,
        (RuntimeThingKind::Armor, _) | (_, RuntimeThingKind::Armor) => RuntimeThingKind::Armor,
        (RuntimeThingKind::Actor, _) | (_, RuntimeThingKind::Actor) => RuntimeThingKind::Actor,
        (RuntimeThingKind::Item, _) | (_, RuntimeThingKind::Item) => RuntimeThingKind::Item,
        (RuntimeThingKind::Region, _) | (_, RuntimeThingKind::Region) => RuntimeThingKind::Region,
        (RuntimeThingKind::Prop, _) | (_, RuntimeThingKind::Prop) => RuntimeThingKind::Prop,
        (RuntimeThingKind::Projectile, _) | (_, RuntimeThingKind::Projectile) => {
            RuntimeThingKind::Projectile
        }
        (RuntimeThingKind::Thing, RuntimeThingKind::Thing) => RuntimeThingKind::Thing,
    }
}

impl RuntimeWorldState {
    pub fn seed_thing_kind(&mut self, thing_guid: i32, kind: RuntimeThingKind) {
        let teleporter_creator_guid = self
            .sequence
            .teleporter_creator_guids
            .get(&thing_guid)
            .copied()
            .unwrap_or(0);
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.kind = merge_runtime_thing_kind(thing.kind, kind);
            if thing.kind == RuntimeThingKind::Prop && teleporter_creator_guid != 0 {
                thing.prop_linked_guid = teleporter_creator_guid;
            }
        }
        match kind {
            RuntimeThingKind::Player => {
                self.player_mut(thing_guid);
            }
            RuntimeThingKind::Actor => {
                self.actor_mut(thing_guid);
            }
            _ => {}
        }
    }

    pub fn seed_thing_collision_profile(
        &mut self,
        thing_guid: i32,
        collide_type: i32,
        radius_bits: u32,
        height_bits: u32,
    ) {
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.collide_type = collide_type;
            thing.collide_radius_bits = radius_bits;
            thing.collide_height_bits = height_bits;
        }
    }

    pub(crate) fn seed_thing_hit_sound_class(&mut self, thing_guid: i32, hit_sound_class: i32) {
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.hit_sound_class = hit_sound_class;
        }
    }

    pub fn seed_thing_flags(&mut self, thing_guid: i32, flags: i32) {
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.flags = flags;
        }
    }

    pub(crate) fn seed_thing_render_flags(&mut self, thing_guid: i32, flags: i32) {
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.render_flags = flags;
        }
    }

    pub(crate) fn seed_thing_template_name(&mut self, thing_guid: i32, template_name: Option<u32>) {
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.template_name = template_name;
        }
    }

    pub fn seed_thing_move_type(&mut self, thing_guid: i32, move_type: i32) {
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.move_type = move_type;
        }
    }

    pub fn seed_thing_expire_time(&mut self, thing_guid: i32, expire_time_ms: i32) {
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.expire_time_ms = expire_time_ms;
        }
    }

    pub fn seed_projectile_profile(
        &mut self,
        projectile_guid: i32,
        flags: i32,
        damage: i32,
        damage_type: i32,
    ) {
        if let Some(projectile) = self.thing_mut(projectile_guid) {
            projectile.kind = RuntimeThingKind::Projectile;
            projectile.projectile_flags = flags;
            projectile.projectile_damage = damage;
            projectile.projectile_damage_type = damage_type;
        }
    }

    pub fn thing(&self, guid: i32) -> Option<&RuntimeThingState> {
        self.things.get(&guid)
    }

    pub(crate) fn thing_mut(&mut self, guid: i32) -> Option<&mut RuntimeThingState> {
        if guid == 0 {
            None
        } else {
            Some(
                self.things
                    .entry(guid)
                    .or_insert_with(|| RuntimeThingState::new(guid)),
            )
        }
    }
}
