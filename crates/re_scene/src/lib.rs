//! CPU-side scene model built from game data: level and model render plans,
//! particle effects, light styles and Chronicle/location layout.
//!
//! Nothing here touches the GPU; `re_render` consumes these plans and
//! `re_game` drives them at runtime.

pub mod animation;
mod camera;
mod chronicle;
mod chronicle_map;
mod cutscene_camera;
mod light_style;
mod particle_fx;
mod particle_runtime;
mod render_scene;
mod scene_particles;
mod screen_effect;
pub mod templates;
pub mod upload;

use re_assets::DataError;

pub use animation::{
    LAST_MOTION_MODE, ModelLipsyncSample, NAD_ANIMATION_FRAMES_PER_SECOND, codex_motion_mode_name,
    mat34_transform_point, motion_mode_matches, sample_model_animation_motion_tag_position,
};
pub use camera::{CAMERA_HORIZONTAL_FOV_DEGREES, CameraViewHalf, SceneBounds, SceneDebugCamera};
pub use chronicle::{
    CHRONICLE_EXIT_FLAG_CLOSED, CHRONICLE_EXIT_FLAG_ONEWAY, CHRONICLE_LOCATION_FLAG_ABYSS,
    CHRONICLE_LOCATION_FLAG_HAVEN, CHRONICLE_LOCATION_FLAG_MAP_VISIBLE, ChronicleExit,
    ChronicleInfo, ChronicleLocation, ChronicleMapIndicatorStyle, ChronicleSceneResolution,
    ChronicleSceneResolutionReason, chronicle_map_indicator_style, load_chronicle, load_chronicles,
    resolve_chronicle_exit_target, resolve_chronicle_scene,
};
pub use chronicle_map::{
    CHRONICLE_MAP_RETURN_TO_GAME_KEY, ChronicleMapBackground, ChronicleMapHit,
    ChronicleMapIndicatorBitmaps, ChronicleMapMarker, ChronicleMapPlan, build_chronicle_map_plan,
    chronicle_map_hit_test, chronicle_map_hover_key, chronicle_map_indicator_bitmaps,
};
pub use cutscene_camera::{
    CUTSCENE_SHOT_ANGULAR_A, CUTSCENE_SHOT_ANGULAR_B, CUTSCENE_SHOT_POV_A, CutsceneShot,
    CutsceneShotActor, CutsceneShotFrame, cutscene_move_progress, cutscene_shot_frame,
};
pub use light_style::LightStyleRuntime;
pub use particle_fx::{
    ParticleEmitterPlan, ParticleFxRuntimePlan, ParticleMaterialBlend, ParticleMaterialPlan,
    ParticleTexturePlan, build_particle_fx_runtime_plan,
    build_particle_fx_runtime_plan_from_game_data, build_particle_fx_runtime_plan_from_table,
    ensure_particle_material, ensure_particle_texture,
};
pub use particle_runtime::{
    ParticleBillboard, ParticleEmitterRuntimeConfig, ParticleEmitterState, ParticleInstance,
    ParticleObjectSpawn, ParticleRuntimeSmokeReport, build_particle_runtime_configs,
    build_particle_runtime_smoke_report,
};
pub use render_scene::{
    ACTOR_DEFAULT_EXPERIENCE, ActorStart, ActorTemplateOverlayRenderProfile,
    ITEM_EFFECT_SLOT_COUNT, LEVEL_BATCH_POLISHED, LEVEL_BATCH_SEEN_PAST, LEVEL_BATCH_WALKED_ON,
    PlayerTemplateRuntimePlan, ProjectileTemplateCombatStats, RenderGlobalLightPlan,
    RenderLevelBatch, RenderLevelBatchPlan, RenderLevelGeometry, RenderLevelLightmapBinding,
    RenderLevelLightmapRef, RenderLevelLightmapTexture, RenderLevelMaterialPassSource,
    RenderLevelMaterialPlan, RenderLevelPassPlan, RenderLevelPlan, RenderLevelPlanePlan,
    RenderLevelPolygon, RenderLevelPortalPlan, RenderLevelSectorTopologyPlan, RenderLevelVertex,
    RenderLocalLightPlan, RenderMaterialPlan, RenderModelAnimationEventPlan,
    RenderModelAnimationKey, RenderModelAnimationPlan, RenderModelAnimationTrack, RenderModelBatch,
    RenderModelBatchPlan, RenderModelBonePlan, RenderModelGeometry, RenderModelInstanceRuntime,
    RenderModelInstanceSurface, RenderModelLighting, RenderModelMaterialPlan,
    RenderModelMotionEntryPlan, RenderModelMotionSetPlan, RenderModelMotionTagPlan,
    RenderModelPassPlan, RenderModelRenderPlan, RenderModelVertex, RenderPassTextureKind,
    RenderSceneActorAiPlan, RenderSceneActorWeaponPlan, RenderSceneBuildCache,
    RenderSceneCameraStartPlan, RenderSceneDrawable, RenderSceneFogPlan, RenderSceneInstance,
    RenderSceneInterestPointPlan, RenderScenePlan, RenderScenePointSoundPlan,
    RenderSceneSectorSoundPlan, RenderSceneStartingItemEffectPlan, RenderSceneStartingItemPlan,
    RenderSceneTwinklePlan, RenderSceneVisualPlan, RenderSceneWeaponFxPlan, RenderSkyAnimationKey,
    RenderSkyAnimationPlan, RenderSkyAnimationTrack, RenderSkyBonePlan, SECTOR_FLAG_GLOBAL_LIGHT,
    STATUS_BAR_HEAD_CAMERA_FAR, STATUS_BAR_HEAD_CAMERA_FOV_DEGREES, STATUS_BAR_HEAD_CAMERA_NEAR,
    STATUS_BAR_HEAD_CAMERA_POSITION, STATUS_BAR_HEAD_SPACING, StatusBarHeadPlan,
    ThingCollisionShapePlan, ThingItemEffectMetadata, ThingItemRequirementMetadata, ThingLight,
    ThingTemplateMetadata, WeaponAttackModeCombatStats, WeaponTemplateCombatStats, WeaponTrail,
    actor_open_hands_drawable_index, actor_secondary_armor_drawable_index,
    actor_weapon_drawable_index, append_model_drawable_to_render_scene_plan_with_cache,
    append_template_instance_to_render_scene_plan_with_cache, build_render_level_plan,
    build_render_level_plan_with_cache, build_render_scene_plan,
    build_render_scene_plan_with_cache, build_status_bar_heads_plan,
    camera_transform_vector_for_orientation, containing_sector_index,
    deactivate_actor_secondary_armor_drawable_in_render_scene_plan,
    deactivate_actor_weapon_drawable_in_render_scene_plan,
    integrate_game_thing_rotational_velocity, level_light_reaches_sector,
    replace_model_drawable_in_render_scene_plan_with_cache,
    replace_player_head_drawable_in_render_scene_plan_with_cache,
    sample_render_model_motion_tag_position, sector_uses_global_light,
    set_actor_no_item_armor_variant_in_render_scene_plan_with_cache,
    set_actor_open_hands_drawable_in_render_scene_plan_with_cache,
    set_actor_secondary_armor_drawable_in_render_scene_plan_with_cache,
    set_actor_weapon_drawable_in_render_scene_plan_with_cache, status_bar_head_lighting,
    status_bar_head_offset, status_bar_heads_view_projection,
    thing_inverse_transform_vector_for_orientation, thing_light_of_template,
    thing_orientation_after_rotation, thing_orientation_degrees_from_mat34,
    thing_orientation_for_forward, thing_orientation_rotation_between, thing_sector_index,
    thing_transform_for_orientation, thing_transform_vector_for_orientation,
    weapon_template_combat_stats_from_templates,
};
pub use scene_particles::{
    SceneParticleInstance, SceneParticlePlan, build_scene_particle_billboards,
    build_scene_particle_plan, build_scene_particle_plan_with_templates,
    resolve_template_particle_emitter_index,
};
pub use screen_effect::{
    CameraScreenEffectCommand, CameraScreenEffectOutput, CameraScreenEffectRuntime,
};
pub use upload::{
    LightmapUploadDesc, MaterialPassUploadDesc, MaterialUploadDesc, ModelAnimationBoneUpload,
    ModelAnimationEventUpload, ModelAnimationKeyUpload, ModelAnimationMotionTagUpload,
    ModelAnimationMouthShapeUpload, ModelAnimationTrackUpload, ModelAnimationUpload,
    ModelAnimationVertexUpload, ModelLightStyleContributionUpload, ModelLightStyleVertexUpload,
    ModelMotionEntryUpload, ModelMotionSetUpload, ModelUploadBatch, ModelUploadDrawable,
    ModelUploadVertex, RenderSceneUpload, SceneCameraStartUpload, SceneVisualUpload,
    SilhouetteShadowUpload, SkyAnimationBoneUpload, SkyAnimationKeyUpload, SkyAnimationTrackUpload,
    SkyAnimationUpload, TextureSemantic, TextureUploadRequest, WorldDynamicLightUpload,
    WorldLightblobReceiverUpload, WorldShadowCasterUpload, WorldShadowReceiverUpload,
    WorldShadowSourceUpload, WorldShadowblobUpload, WorldUploadBatch, WorldUploadLightmapBinding,
    WorldUploadPlan, WorldUploadVertex, build_scene_upload, build_scene_upload_after,
    update_models_in_upload,
};
