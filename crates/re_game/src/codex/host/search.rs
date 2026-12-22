//! Searches scripts make for things around a place.
use super::*;

/// How many searches there can be at once.
const SEARCHES: usize = 128;
const FURTHEST: f32 = 5000.0;
const USUAL_RADIUS: f32 = 256.0;
const MOST_FOUND: usize = 256;

#[derive(Debug, Clone, Default)]
pub(crate) struct Search {
    /// One bit for each type of thing the search passes over.
    ignored: u32,
    found: Vec<i32>,
}

/// The number of a thing's type.
fn type_number(kind: RuntimeThingKind) -> Option<u32> {
    use RuntimeThingKind as Kind;
    Some(match kind {
        Kind::Actor => 0,
        Kind::Item => 1,
        Kind::Prop => 2,
        Kind::Region => 3,
        Kind::Projectile => 4,
        Kind::Weapon => 5,
        Kind::Armor => 6,
        Kind::Player => 7,
        Kind::Thing => return None,
    })
}

impl RuntimeCodexHost {
    /// The number of a thing's type, `None` for what is no thing at all.
    pub(crate) fn thing_type_number(&self, guid: i32) -> Option<u32> {
        let kind = *self.thing_kinds_by_guid.get(&guid)?;
        type_number(kind).or_else(|| self.thing_template_metadata(guid)?.thing_type)
    }

    /// The sectors of the scene, which a search spreads through.
    pub(crate) fn seed_sectors(
        &mut self,
        sectors: std::sync::Arc<Vec<re_scene::RenderLevelSectorTopologyPlan>>,
    ) {
        self.sectors = sectors;
    }

    /// Answers with the number of a new search, or -1 when there are too many.
    pub(crate) fn search_create(&mut self) -> CodexNativeOutcome {
        let free = self.searches.iter().position(Option::is_none);
        let number = free.unwrap_or(self.searches.len());
        if number >= SEARCHES {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        self.searches
            .resize(self.searches.len().max(number + 1), None);
        self.searches[number] = Some(Search::default());
        CodexNativeOutcome::Returned(CodexHostValue::Int(number as i32))
    }

    fn search(&mut self, args: &[CodexHostValue]) -> Option<&mut Search> {
        let number = usize::try_from(receiver_guid(args)?).ok()?;
        self.searches.get_mut(number)?.as_mut()
    }

    pub(crate) fn search_free(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let number = receiver_guid(args).and_then(|number| usize::try_from(number).ok());
        if let Some(search) = number.and_then(|number| self.searches.get_mut(number)) {
            *search = None;
        }
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn search_ignore_all(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if let Some(search) = self.search(args) {
            search.ignored = u32::MAX;
        }
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn search_accept_type(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let accepted = int_arg(args, 1).filter(|accepted| (0..11).contains(accepted));
        if let (Some(search), Some(accepted)) = (self.search(args), accepted) {
            search.ignored &= !(1 << accepted);
        }
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn search_count(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let count = self.search(args).map_or(0, |search| search.found.len());
        CodexNativeOutcome::Returned(CodexHostValue::Int(count as i32))
    }

    pub(crate) fn search_result(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let index = int_arg(args, 1).and_then(|index| usize::try_from(index).ok());
        let found = self
            .search(args)
            .and_then(|search| search.found.get(index?).copied());
        CodexNativeOutcome::Returned(CodexHostValue::Int(found.unwrap_or(0)))
    }

    /// Finds what a sphere touches, whoever asks included. Answers with how much was found, or
    /// -1 when nobody asks or the place is outside the scene.
    pub(crate) fn search_sphere(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let nothing = CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        let (Some(center), Some(radius), Some(asking)) = (
            float_array3_arg(args, 1).flatten(),
            args.get(2).and_then(|&radius| match radius {
                CodexHostValue::FloatBits(bits) => Some(f32::from_bits(bits)),
                _ => None,
            }),
            int_arg(args, 3),
        ) else {
            return nothing;
        };
        let Some(ignored) = self.search(args).map(|search| search.ignored) else {
            return nothing;
        };
        if !self.thing_kinds_by_guid.contains_key(&asking) {
            return nothing;
        }
        let center = center.map(f32::from_bits);
        let radius = if radius > 0.0 && radius <= FURTHEST {
            radius
        } else {
            USUAL_RADIUS
        };
        let Some(reached) = self.sectors_reached(center, radius) else {
            return nothing;
        };
        let mut found: Vec<i32> = self
            .thing_kinds_by_guid
            .iter()
            .filter(|&(_, &kind)| {
                type_number(kind).is_some_and(|number| ignored & (1 << number) == 0)
            })
            .map(|(&guid, _)| guid)
            .filter(|&guid| self.touches(guid, center, radius, &reached))
            .collect();
        found.truncate(MOST_FOUND);
        let count = found.len() as i32;
        if let Some(search) = self.search(args) {
            search.found = found;
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(count))
    }

    /// The sectors a sphere gets to from the one it is in, through every opening it is in front
    /// of and near enough to. `None` outside the scene; empty in a scene that has no sectors.
    fn sectors_reached(&self, center: [f32; 3], radius: f32) -> Option<Vec<u32>> {
        if self.sectors.is_empty() {
            return Some(Vec::new());
        }
        let mut reached = vec![re_scene::containing_sector_index(
            &self.sectors,
            center,
            None,
        )?];
        let mut next = 0;
        while let Some(&sector) = reached.get(next) {
            next += 1;
            let Some(sector) = self.sectors.get(sector as usize) else {
                continue;
            };
            for portal in &sector.portals {
                let before: f32 = (0..3)
                    .map(|axis| {
                        (center[axis] - portal.plane_point[axis]) * portal.plane_normal[axis]
                    })
                    .sum();
                if let Some(beyond) = portal.linked_sector_index
                    && (0.0..radius).contains(&before)
                    && !reached.contains(&beyond)
                {
                    reached.push(beyond);
                }
            }
        }
        Some(reached)
    }

    /// Whether the sphere touches a thing in one of the sectors it reaches. No script looks for
    /// things with boxes for shapes, so those are never touched.
    fn touches(&self, guid: i32, center: [f32; 3], radius: f32, reached: &[u32]) -> bool {
        let flags = self.thing_flags_by_guid.get(&guid);
        let bits =
            |of: &BTreeMap<i32, u32>| of.get(&guid).map_or(0.0, |&bits| f32::from_bits(bits));
        let (Some(at), Some(&shape)) = (
            self.thing_frame_positions_by_guid
                .get(&guid)
                .and_then(|places| places.first()),
            self.thing_collide_type_by_guid.get(&guid),
        ) else {
            return false;
        };
        if self.removed_thing_guids.contains(&guid)
            || flags.is_some_and(|flags| flags & crate::sim::THING_FLAG_DISABLECOLLIDE != 0)
        {
            return false;
        }
        let [x, y, z] = at.map(f32::from_bits);
        let reach = radius + bits(&self.thing_collide_radius_bits_by_guid);
        let across = (x - center[0]).hypot(y - center[1]);
        let touched = match shape {
            1 => across.hypot(z - center[2]) <= reach,
            2 => {
                let top = z + bits(&self.thing_collide_height_bits_by_guid);
                across <= reach && top + radius >= center[2] && center[2] + radius >= z
            }
            _ => false,
        };
        touched
            && (reached.is_empty()
                || re_scene::containing_sector_index(&self.sectors, [x, y, z + 4.0], None)
                    .is_some_and(|sector| reached.contains(&sector)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(value: i32) -> CodexHostValue {
        CodexHostValue::Int(value)
    }

    fn room(
        from: f32,
        to: f32,
        door: Option<(f32, f32, u32)>,
    ) -> re_scene::RenderLevelSectorTopologyPlan {
        let plane = |facing: f32, at: f32| re_scene::RenderLevelPlanePlan {
            normal: [facing, 0.0, 0.0],
            distance: at * facing,
        };
        let portals = door.map(|(at, facing, beyond)| re_scene::RenderLevelPortalPlan {
            linked_sector_index: Some(beyond),
            vertices: [[0.0; 3]; 4],
            plane_point: [at, 0.0, 0.0],
            plane_normal: [facing, 0.0, 0.0],
        });
        re_scene::RenderLevelSectorTopologyPlan {
            flags: 0,
            containment_planes: vec![plane(1.0, from), plane(-1.0, to)],
            portals: portals.into_iter().collect(),
        }
    }

    #[test]
    fn a_sphere_finds_the_living_it_touches_in_the_rooms_it_reaches() {
        let mut host = RuntimeCodexHost::new(Default::default());
        let mut put = |guid, kind, x: f32| {
            host.register_thing_kind(guid, kind);
            host.seed_thing_position_bits(guid, [x, 0.0, 0.0].map(f32::to_bits));
            host.seed_thing_collision_profile(guid, 2, 10f32.to_bits(), 80f32.to_bits());
        };
        put(1, RuntimeThingKind::Player, 0.0);
        put(2, RuntimeThingKind::Actor, 105.0);
        put(3, RuntimeThingKind::Item, 20.0);
        put(4, RuntimeThingKind::Actor, 115.0);
        put(5, RuntimeThingKind::Actor, -60.0);
        host.seed_sectors(std::sync::Arc::new(vec![
            room(-50.0, 50.0, Some((50.0, -1.0, 1))),
            room(50.0, 200.0, None),
            room(-200.0, -50.0, None),
        ]));
        let ask = |host: &mut RuntimeCodexHost, search: i32, radius: f32| {
            let at = CodexHostValue::FloatArray3([0; 3]);
            let radius = CodexHostValue::FloatBits(radius.to_bits());
            host.search_sphere(&[int(search), at, radius, int(1)])
        };
        assert_eq!(host.search_create(), CodexNativeOutcome::Returned(int(0)));
        assert_eq!(host.search_create(), CodexNativeOutcome::Returned(int(1)));
        host.search_ignore_all(&[int(0)]);
        assert_eq!(
            ask(&mut host, 0, 100.0),
            CodexNativeOutcome::Returned(int(0))
        );
        for kind in [0, 7] {
            host.search_accept_type(&[int(0), int(kind)]);
        }
        assert_eq!(
            ask(&mut host, 0, 100.0),
            CodexNativeOutcome::Returned(int(2))
        );
        for (index, guid) in [(0, 1), (1, 2), (2, 0)] {
            let found = host.search_result(&[int(0), int(index)]);
            assert_eq!(found, CodexNativeOutcome::Returned(int(guid)));
        }
        // The way to the next room is further off than this.
        assert_eq!(
            ask(&mut host, 0, 49.0),
            CodexNativeOutcome::Returned(int(1))
        );
        host.search_free(&[int(0)]);
        assert_eq!(
            ask(&mut host, 0, 100.0),
            CodexNativeOutcome::Returned(int(-1))
        );
        assert_eq!(host.search_create(), CodexNativeOutcome::Returned(int(0)));
    }
}
