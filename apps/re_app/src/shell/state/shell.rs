//! The window shell and its event loop.

use super::*;

#[cfg(target_os = "windows")]
pub(crate) fn fast_random_seed_ms() -> u32 {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    unsafe extern "system" {
        fn GetLocalTime(system_time: *mut SystemTime);
    }

    let mut time = SystemTime::default();
    unsafe { GetLocalTime(&mut time) };
    (u32::from(time.minute) * 60 + u32::from(time.second)) * 1000 + u32::from(time.milliseconds)
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn fast_random_seed_ms() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| (duration.as_millis() % 3_600_000) as u32)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WindowActorShapeShiftRenderSnapshot {
    pub(crate) model_name: Option<String>,
    pub(crate) motion_set_name: Option<String>,
    pub(crate) head_model_name: Option<String>,
    pub(crate) head_motion_set_name: Option<String>,
}

/// The scene on screen, out of the way while the next one loads.
pub(crate) struct ShownScene {
    pub(crate) renderer: re_render::SceneRenderPipeline,
    pub(crate) upload: Option<re_scene::RenderSceneUpload>,
    pub(crate) bounds: Option<re_scene::SceneBounds>,
}

/// A scene built ahead of time and not entered yet.
pub(crate) struct WindowStaticSceneCacheEntry {
    pub(crate) upload: re_scene::RenderSceneUpload,
    pub(crate) bounds: Option<re_scene::SceneBounds>,
    pub(crate) scene_renderer: re_render::SceneRenderPipeline,
    pub(crate) player_visual: Option<WindowPlayerVisualState>,
    pub(crate) player_models: WindowPlayerModels,
    /// The index and guid of each thing of the scene the upload was built for. The renderer
    /// knows things by guid, so it serves only a scene whose things go by the same ones.
    pub(crate) thing_guids: Vec<(usize, u32)>,
}

/// The index and guid of each thing of a scene.
pub(crate) fn scene_thing_guids(plan: &re_scene::RenderScenePlan) -> Vec<(usize, u32)> {
    let mut guids: Vec<_> = plan
        .instances
        .iter()
        .map(|instance| (instance.thing_index, instance.thing_guid))
        .collect();
    guids.sort_unstable();
    guids
}

#[derive(Debug, Clone)]
pub(crate) struct WindowActiveCameraPath {
    pub(crate) request: CameraPathRequest,
    pub(crate) path: re_game::CameraPath,
    pub(crate) distance: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WindowDisciplinePaneState {
    pub(crate) group_index: usize,
    pub(crate) tab_offset: usize,
    pub(crate) row_offsets: BTreeMap<usize, usize>,
    pub(crate) pressed_control: Option<re_ui::DisciplinePaneControl>,
    pub(crate) drag_discipline_name: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowActiveDisciplineCast {
    pub(crate) expires_at: Instant,
    pub(crate) motion_mode: i32,
    pub(crate) source_session_index: usize,
    pub(crate) source_item_guid: i32,
    pub(crate) target_guid: i32,
    pub(crate) target_position_bits: Option<[u32; 3]>,
    pub(crate) discipline_name: Option<u32>,
    pub(crate) level: i32,
    pub(crate) flags: u32,
    pub(crate) max_distance_bits: u32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct WindowControlState {
    pub(crate) move_target: Option<[f32; 3]>,
    /// The spot the current walk set out for, and whether the player runs there. The pace is
    /// chosen once, when the walk starts.
    pub(crate) move_pace: Option<([f32; 3], bool)>,
    /// While the player steps aside around a thing in the way: the spot beside the way being
    /// walked to, and the spot the walk is really for. Holds only while `move_target` is the
    /// spot beside the way.
    pub(crate) move_detour: Option<MoveDetour>,
    /// The way the walk to `move_target` takes over the level's floors.
    pub(crate) move_route: Option<MoveRoute>,
    /// The walk to this spot stands still until then, before it tries again.
    pub(crate) move_hold: Option<([f32; 3], Instant)>,
    /// The walk to this spot has already waited once for someone in the way.
    pub(crate) move_waited_for: Option<[f32; 3]>,
    pub(crate) pending_interactable: Option<PendingInteract>,
    /// When the player walking up to `pending_interactable` next checks whether it is in reach.
    pub(crate) pending_use_check_at: Option<Instant>,
    pub(crate) pending_teleporter: Option<i32>,
    pub(crate) pending_pickup_item: Option<i32>,
    pub(crate) pending_drop_item: Option<WindowPendingDrop>,
    pub(crate) pending_unstake: Option<WindowPendingUnstake>,
    pub(crate) pending_attack_target: Option<i32>,
    pub(crate) pending_discipline_approach: Option<WindowPendingDisciplineApproach>,
    /// The one the player walks up to for a drink.
    pub(crate) pending_feed_target: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MoveRoute {
    /// The spot the way was found for.
    pub(crate) goal: [f32; 3],
    /// The spots left to walk through, the goal last. Empty when there is no known way and the
    /// walk just heads straight there.
    pub(crate) stops: std::collections::VecDeque<[f32; 3]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MoveDetour {
    pub(crate) aside: [f32; 3],
    pub(crate) goal: [f32; 3],
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowPendingDrop {
    pub(crate) item_guid: i32,
    pub(crate) target_position: [f32; 3],
    pub(crate) next_check_at: Instant,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowPendingUnstake {
    pub(crate) target_guid: i32,
    pub(crate) next_check_at: Instant,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowPendingDisciplineApproach {
    pub(crate) source_session_index: usize,
    pub(crate) source_item_guid: i32,
    pub(crate) actor_guid: i32,
    pub(crate) target_guid: i32,
    pub(crate) discipline_name: Option<u32>,
    pub(crate) level: i32,
    pub(crate) flags: u32,
    pub(crate) motion_mode: i32,
    pub(crate) max_distance_bits: u32,
    pub(crate) resource_stat: i32,
    pub(crate) resource_cost_bits: u32,
    pub(crate) resource_sufficient: Option<bool>,
    pub(crate) recast_time_ms: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowConversationChoiceState {
    pub(crate) script_guid: i32,
    pub(crate) starter_guid: i32,
    pub(crate) voice_keys: Vec<String>,
    pub(crate) offered_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowConversationLipsyncState {
    pub(crate) speaker_guid: i32,
    pub(crate) shape_timeline: Vec<u8>,
}

pub(crate) fn compare_click_targets(a: &ClickTarget, b: &ClickTarget) -> std::cmp::Ordering {
    a.distance()
        .total_cmp(&b.distance())
        .then_with(|| a.priority().cmp(&b.priority()))
}

pub(crate) fn best_click_target(
    interaction: Option<InteractionHit>,
    teleporter: Option<TeleporterTarget>,
    item: Option<ItemTarget>,
    unstake: Option<CombatTarget>,
    attack: Option<CombatTarget>,
) -> Option<ClickTarget> {
    interaction
        .map(ClickTarget::Interactable)
        .into_iter()
        .chain(teleporter.map(ClickTarget::Teleporter))
        .chain(unstake.map(ClickTarget::Unstake))
        .chain(item.map(ClickTarget::Item))
        .chain(attack.map(ClickTarget::Attack))
        .min_by(compare_click_targets)
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WindowFrameDiagnostics {
    pub(crate) frame_ms: f32,
    pub(crate) camera_ms: f32,
    pub(crate) scene_update_ms: f32,
    pub(crate) scene_anim_total_ms: f32,
    pub(crate) scene_anim_light_styles_ms: f32,
    pub(crate) scene_anim_visible_ms: f32,
    pub(crate) scene_anim_model_ms: f32,
    pub(crate) scene_anim_model_light_ms: f32,
    pub(crate) scene_anim_material_ms: f32,
    pub(crate) particle_update_ms: f32,
    pub(crate) console_update_ms: f32,
    pub(crate) render_ms: f32,
    pub(crate) surface_acquire_ms: f32,
    pub(crate) surface_encode_ms: f32,
    pub(crate) surface_submit_present_ms: f32,
    pub(crate) draw_items: usize,
    pub(crate) visible_draw_items: usize,
    pub(crate) culled_draw_items: usize,
    pub(crate) world_dynamic_lights: usize,
    pub(crate) world_shadowblobs: usize,
    pub(crate) silhouette_shadows: usize,
    pub(crate) model_animation_drawables: usize,
    pub(crate) visible_model_drawables: usize,
    pub(crate) model_light_style_vertices: usize,
    pub(crate) particle_billboards: usize,
    pub(crate) particle_draw_items: usize,
    pub(crate) status: Option<re_render::SurfaceFrameStatus>,
}

impl WindowFrameDiagnostics {
    /// Notes how much of the scene there is and how much is in view.
    pub(crate) fn count(&mut self, scene: &re_render::SceneRenderPipelineStats) {
        self.draw_items = scene.draw_items;
        self.visible_draw_items = scene.visible_draw_items;
        self.culled_draw_items = scene.culled_draw_items;
        self.world_dynamic_lights = scene.world_dynamic_lights;
        self.world_shadowblobs = scene.world_shadowblobs;
        self.silhouette_shadows = scene.silhouette_shadows;
        self.model_animation_drawables = scene.model_animation_drawables;
        self.visible_model_drawables = scene.visible_model_drawables;
        self.model_light_style_vertices = scene.model_light_style_vertices;
    }
}

pub(crate) fn format_frame_diagnostics(frame: WindowFrameDiagnostics) -> String {
    format!(
        "frame_ms={:.2} camera_ms={:.2} scene_update_ms={:.2} scene_anim=[total={:.2} styles={:.2} visible={:.2} model={:.2} model_light={:.2} material={:.2}] particle_update_ms={:.2} console_update_ms={:.2} render_ms={:.2} surface_acquire_ms={:.2} surface_encode_ms={:.2} surface_present_ms={:.2} draw_items={} visible_draw_items={} culled_draw_items={} world_dynamic_lights={} world_shadowblobs={} silhouette_shadows={} model_anim_drawables={} visible_model_drawables={} model_light_style_vertices={} particle_billboards={} particle_draw_items={} status={:?}",
        frame.frame_ms,
        frame.camera_ms,
        frame.scene_update_ms,
        frame.scene_anim_total_ms,
        frame.scene_anim_light_styles_ms,
        frame.scene_anim_visible_ms,
        frame.scene_anim_model_ms,
        frame.scene_anim_model_light_ms,
        frame.scene_anim_material_ms,
        frame.particle_update_ms,
        frame.console_update_ms,
        frame.render_ms,
        frame.surface_acquire_ms,
        frame.surface_encode_ms,
        frame.surface_submit_present_ms,
        frame.draw_items,
        frame.visible_draw_items,
        frame.culled_draw_items,
        frame.world_dynamic_lights,
        frame.world_shadowblobs,
        frame.silhouette_shadows,
        frame.model_animation_drawables,
        frame.visible_model_drawables,
        frame.model_light_style_vertices,
        frame.particle_billboards,
        frame.particle_draw_items,
        frame.status,
    )
}

pub(crate) fn game_walk_target_pulse(elapsed_seconds: f32) -> Option<(f32, f32)> {
    if !elapsed_seconds.is_finite() || elapsed_seconds < 0.0 {
        return None;
    }
    let remaining = 1.0 - elapsed_seconds.min(1.0);
    if remaining <= 0.0 {
        return None;
    }
    Some((remaining * 31.8 + 0.2, remaining))
}

pub(crate) fn walk_target_world_corners(
    position: [f32; 3],
    normal: [f32; 3],
    half_size: f32,
) -> [[f32; 3]; 4] {
    let normal = glam::Vec3::from_array(normal)
        .try_normalize()
        .unwrap_or(glam::Vec3::Z);
    let reference = if normal.z.abs() < 0.9 {
        glam::Vec3::Z
    } else {
        glam::Vec3::Y
    };
    let tangent = reference
        .cross(normal)
        .try_normalize()
        .unwrap_or(glam::Vec3::X);
    let bitangent = normal
        .cross(tangent)
        .try_normalize()
        .unwrap_or(glam::Vec3::Y);
    let center = glam::Vec3::from_array(position);
    [
        (center - tangent * half_size + bitangent * half_size).to_array(),
        (center + tangent * half_size + bitangent * half_size).to_array(),
        (center + tangent * half_size - bitangent * half_size).to_array(),
        (center - tangent * half_size - bitangent * half_size).to_array(),
    ]
}

pub(crate) struct WindowSceneParticleRuntime {
    pub(crate) emitters: Vec<WindowSceneParticleEmitter>,
    pub(crate) lens_flare_sources: Vec<WindowLensFlareSource>,
    pub(crate) twinkle_sources: Vec<WindowTwinkleSource>,
    pub(crate) walk_target_pulse: Option<WindowWalkTargetPulse>,
    pub(crate) twinkle_last_time: Option<Instant>,
    pub(crate) last_time_ms: Option<u64>,
    /// The turn of liquid groups, which all its liquids share.
    pub(crate) liquid_turn: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    pub(crate) game_random: Option<re_core::rng::SharedRandom>,
    pub(crate) game_fast_random: Option<re_core::rng::SharedFastRandom>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowLensFlareSource {
    pub(crate) position: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WindowTwinkleSource {
    pub(crate) thing_guid: i32,
    pub(crate) position: [f32; 3],
    pub(crate) render_flags: i32,
    pub(crate) active: bool,
    pub(crate) material_index: usize,
    pub(crate) material_blend: re_scene::ParticleMaterialBlend,
    pub(crate) texture_indices: Vec<usize>,
    pub(crate) size: f32,
    pub(crate) color_argb: u32,
    pub(crate) fade: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowWalkTargetPulse {
    pub(crate) position: [f32; 3],
    pub(crate) normal: [f32; 3],
    pub(crate) started_at: Instant,
}

pub(crate) struct WindowSceneParticleEmitter {
    pub(crate) thing_guid: Option<i32>,
    pub(crate) position: [f32; 3],
    pub(crate) orientation_degrees: [f32; 3],
    pub(crate) second_frame_position: Option<[f32; 3]>,
    /// Whether it makes particles; let go of, it only lasts until the last of them is gone.
    pub(crate) enabled: bool,
    /// Whether its particles are out of sight; they go on all the same.
    pub(crate) hidden: bool,
    pub(crate) runtime_attachment: Option<WindowRuntimeParticleAttachment>,
    pub(crate) weapon_trail: Option<WindowWeaponTrail>,
    pub(crate) state: re_scene::ParticleEmitterState,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WindowParticleObjectSpawn {
    pub(crate) owner_guid: i32,
    pub(crate) spawn: re_scene::ParticleObjectSpawn,
}

/// The trail the weapon of a swinging actor draws in the air.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowWeaponTrail {
    pub(crate) actor_guid: i32,
    /// The bone of the actor's hand.
    pub(crate) bone_index: u32,
    /// The two ends of the line that draws it, in the bone's frame.
    pub(crate) line: [[f32; 3]; 2],
}

/// Keyboard and mouse state of the desktop frontend.
#[derive(Default)]
pub(crate) struct DesktopInput {
    pub(crate) keys: re_input::KeyboardState,
    pub(crate) pointer: re_input::PointerState,
    pub(crate) movement: re_input::MovementBindings,
    pub(crate) last_frame: Option<Instant>,
}

/// Advancement screen: the game-side snapshot plus what the screen shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WindowAdvancementState {
    pub(crate) snapshot: AdvancementSnapshot,
    pub(crate) discipline_group_index: usize,
    pub(crate) discipline_tab_offset: usize,
    pub(crate) discipline_row_offsets: BTreeMap<usize, usize>,
    pub(crate) pressed_control: Option<re_ui::AdvancementPressedControl>,
}
