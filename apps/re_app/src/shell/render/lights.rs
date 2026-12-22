//! The light that things give off.

use super::*;

/// A value of a light on its way to another.
#[derive(Debug, Clone, Copy)]
struct LightRamp {
    from: [f32; 3],
    to: [f32; 3],
    started_at: Instant,
    length_ms: f32,
}

impl LightRamp {
    fn at(&self, now: Instant) -> [f32; 3] {
        let elapsed = now.saturating_duration_since(self.started_at).as_secs_f32() * 1000.0;
        let done = if elapsed < self.length_ms {
            elapsed / self.length_ms
        } else {
            1.0
        };
        std::array::from_fn(|index| self.from[index] + (self.to[index] - self.from[index]) * done)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowThingLight {
    pub(crate) light: re_scene::ThingLight,
    pub(crate) on: bool,
    intensity: Option<LightRamp>,
    radius: Option<LightRamp>,
    color: Option<LightRamp>,
}

impl WindowThingLight {
    pub(crate) fn new(light: re_scene::ThingLight) -> Self {
        Self {
            light,
            on: true,
            intensity: None,
            radius: None,
            color: None,
        }
    }

    pub(crate) fn advance(&mut self, now: Instant) {
        if let Some(ramp) = &self.intensity {
            self.light.intensity = ramp.at(now)[0];
        }
        if let Some(ramp) = &self.radius {
            self.light.radius = ramp.at(now)[0];
        }
        if let Some(ramp) = &self.color {
            self.light.color_rgb = ramp.at(now);
        }
    }

    /// Obeys a step of an explosion's script. Steps that are not about light change nothing.
    pub(crate) fn obey(&mut self, event: &re_formats::ExplosionEvent, now: Instant) {
        use re_formats::ExplosionCommandType as Step;
        self.advance(now);
        let step = re_formats::explosion_command_type_for_name(&event.command);
        // The way the step goes, the value it goes to and, unless it is there at once, the time
        // it takes.
        let ramp = |from: [f32; 3], count: usize| {
            let (way, values) = event.arguments.split_first()?;
            let mut to = from;
            for (index, to) in to.iter_mut().enumerate().take(count) {
                *to = values.get(index)?.parse().ok()?;
            }
            let length_ms = values
                .get(count)
                .filter(|_| way.eq_ignore_ascii_case("RAMP"))
                .map_or(0, |value| parse_nex_atoi(value));
            Some(LightRamp {
                from,
                to,
                started_at: now,
                length_ms: length_ms as f32,
            })
        };
        match step {
            Step::DynaOn => self.on = true,
            Step::DynaOff => self.on = false,
            Step::DynaIntensity => {
                self.intensity = ramp([self.light.intensity; 3], 1).or(self.intensity);
            }
            Step::DynaRadius => self.radius = ramp([self.light.radius; 3], 1).or(self.radius),
            Step::DynaColor => self.color = ramp(self.light.color_rgb, 3).or(self.color),
            Step::DynaStyle => {
                if let Some(style) = event.arguments.first() {
                    self.light.style_id = parse_nex_atoi(style).max(0) as u32;
                }
            }
            _ => {}
        }
        self.advance(now);
    }
}

/// The lights of the things at play.
#[derive(Default)]
pub(crate) struct WindowThingLights {
    /// Every thing seen so far with the light it gives off, if any.
    things: BTreeMap<i32, Option<WindowThingLight>>,
    /// The same for the templates of things.
    templates: BTreeMap<String, Option<re_scene::ThingLight>>,
}

impl WindowThingLights {
    /// Forgets the things of a scene that is left.
    pub(crate) fn clear(&mut self) {
        self.things.clear();
    }
}

impl WindowShell {
    /// The light of a thing seen for the first time.
    fn light_of_new_thing(&mut self, guid: i32) -> Option<WindowThingLight> {
        let name = self.script_runtime.as_ref()?.thing_template_name(guid)?;
        if let Some(&light) = self.thing_lights.templates.get(&name) {
            return light.map(WindowThingLight::new);
        }
        let light = self
            .render_build_cache
            .template_files(&self.provider)
            .and_then(|files| re_scene::thing_light_of_template(&files, &name))
            .unwrap_or_default();
        self.thing_lights.templates.insert(name, light);
        light.map(WindowThingLight::new)
    }

    /// Lets a step of an explosion's script change the light of the explosion.
    pub(crate) fn change_explosion_light(
        &mut self,
        guid: i32,
        event: &re_formats::ExplosionEvent,
        now: Instant,
    ) {
        let light = match self.thing_lights.things.get(&guid) {
            Some(light) => *light,
            None => self.light_of_new_thing(guid),
        };
        let light = light.map(|mut light| {
            light.obey(event, now);
            light
        });
        self.thing_lights.things.insert(guid, light);
    }

    /// The lights falling on the scene now.
    pub(crate) fn shining_things(
        &mut self,
        now: Instant,
    ) -> Vec<re_scene::WorldDynamicLightUpload> {
        let Some(runtime) = &self.script_runtime else {
            return Vec::new();
        };
        let here = runtime
            .world_state
            .things
            .iter()
            .filter(|(_, thing)| {
                thing.in_world && !thing.removed && thing.flags & THING_FLAG_REMOVE == 0
            })
            .map(|(&guid, _)| guid)
            .collect::<Vec<_>>();
        let new = here
            .iter()
            .copied()
            .filter(|guid| !self.thing_lights.things.contains_key(guid))
            .collect::<Vec<_>>();
        for guid in new {
            let light = self.light_of_new_thing(guid);
            self.thing_lights.things.insert(guid, light);
        }
        let here = here.into_iter().collect::<BTreeSet<_>>();
        let lit = self
            .thing_lights
            .things
            .iter_mut()
            .filter(|(guid, _)| here.contains(guid))
            .filter_map(|(&guid, light)| {
                let light = light.as_mut()?;
                light.advance(now);
                light.on.then_some((guid, light.light))
            })
            .collect::<Vec<_>>();
        lit.into_iter()
            .filter_map(|(guid, light)| {
                let position = self.attached_thing_position(guid).or_else(|| {
                    let runtime = self.script_runtime.as_ref()?;
                    runtime
                        .thing_belongs_to_current_location(guid)
                        .then(|| runtime.thing_position(guid))?
                })?;
                light.shining_from(u32::try_from(guid).ok()?, position)
            })
            .collect()
    }

    pub(crate) fn sync_thing_lights(&mut self, now: Instant) {
        let lights = self.shining_things(now);
        if let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer) {
            scene_renderer.set_thing_lights(renderer.device(), &lights);
        }
    }
}

#[test]
fn an_explosion_changes_its_light_step_by_step() {
    let start = Instant::now();
    let after = |ms: u64| start + Duration::from_millis(ms);
    let step = |command: &str, arguments: &[&str]| re_formats::ExplosionEvent {
        time_ms: 0,
        command: command.into(),
        arguments: arguments.iter().map(|&it| it.into()).collect(),
    };
    let mut light = WindowThingLight::new(re_scene::ThingLight {
        intensity: 100.0,
        radius: 200.0,
        attenuation: 0.5,
        color_rgb: [0.0, 100.0, 200.0],
        light_type: 0,
        style_id: 1,
    });
    light.obey(&step("DYNAINTENSITY", &["RAMP", "300.0", "200"]), start);
    light.obey(
        &step("DYNACOLOR", &["RAMP", "100", "0", "200", "100"]),
        start,
    );
    light.advance(after(50));
    assert_eq!(light.light.intensity, 150.0);
    assert_eq!(light.light.color_rgb, [50.0, 50.0, 200.0]);
    // Another ramp starts from where the last one got to.
    light.obey(&step("DYNAINTENSITY", &["RAMP", "0", "50"]), after(100));
    assert_eq!(light.light.intensity, 200.0);
    light.advance(after(125));
    assert_eq!(light.light.intensity, 100.0);
    light.advance(after(500));
    assert_eq!(light.light.intensity, 0.0);
    assert_eq!(light.light.color_rgb, [100.0, 0.0, 200.0]);

    light.obey(&step("DYNARADIUS", &["INSTANT", "64"]), after(500));
    light.obey(&step("DYNASTYLE", &["3"]), after(500));
    light.obey(&step("DYNAOFF", &[]), after(500));
    assert_eq!((light.light.radius, light.light.style_id), (64.0, 3));
    assert!(!light.on);
    // How the light fades with distance was settled as it was lit.
    assert_eq!(light.light.attenuation, 0.5);
}
