//! Animated model updates and skinning.

use super::*;
use rayon::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub struct GpuModelAnimationDrawable {
    pub vertex_base: u32,
    pub vertex_count: u32,
    pub drawable_index: Option<usize>,
    pub parent_pose_drawable_index: Option<usize>,
    pub animation: ModelAnimationUpload,
    pub animation_start_time_ms: u64,
    pub animation_speed: f32,
    pub looping: bool,
    /// Pose the current clip is fading in over, while the fade lasts.
    pub crossfade: Option<ModelPoseCrossfade>,
}

pub(crate) fn model_animation_event_crossings(
    animation: &ModelAnimationUpload,
    animation_start_time_ms: u64,
    animation_speed: f32,
    looping: bool,
    previous_animation_time_ms: u64,
    animation_time_ms: u64,
) -> Vec<(f64, u32, usize)> {
    if animation.hold_first_frame
        || animation_time_ms <= previous_animation_time_ms
        || animation_time_ms <= animation_start_time_ms
    {
        return Vec::new();
    }
    let duration_frames = animation.duration_ms as f64;
    if !duration_frames.is_finite() || duration_frames <= 0.0 {
        return Vec::new();
    }
    let speed = if animation_speed.is_finite() && animation_speed > 0.0 {
        animation_speed as f64
    } else {
        1.0
    };
    let previous_ms = previous_animation_time_ms.max(animation_start_time_ms);
    let previous_frame = previous_ms.saturating_sub(animation_start_time_ms) as f64
        * speed
        * NAD_ANIMATION_FRAMES_PER_SECOND as f64
        / 1000.0;
    let current_frame = animation_time_ms.saturating_sub(animation_start_time_ms) as f64
        * speed
        * NAD_ANIMATION_FRAMES_PER_SECOND as f64
        / 1000.0;
    if current_frame <= previous_frame {
        return Vec::new();
    }

    let mut crossed = Vec::new();
    for (tag_index, tag) in animation.event_tags.iter().enumerate() {
        let tag_frame = tag.frame as f64;
        if !tag_frame.is_finite() || tag_frame < 0.0 || tag_frame >= duration_frames {
            continue;
        }
        let first_cycle = ((previous_frame - tag_frame) / duration_frames).floor() as i64 + 1;
        let last_cycle = if looping {
            ((current_frame - tag_frame) / duration_frames).floor() as i64
        } else if previous_frame < duration_frames {
            0
        } else {
            -1
        };
        for cycle in first_cycle.max(0)..=last_cycle {
            let crossing_frame = tag_frame + cycle as f64 * duration_frames;
            if crossing_frame <= previous_frame || crossing_frame > current_frame {
                continue;
            }
            let crossing_time_ms = animation_start_time_ms as f64
                + crossing_frame * 1000.0 / (speed * NAD_ANIMATION_FRAMES_PER_SECOND as f64);
            crossed.push((crossing_time_ms, tag.tag_type, tag_index));
        }
    }
    crossed.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.cmp(&b.2)));
    crossed
}

/// Gives the models of a changed scene the clips they played before the change, right where
/// they were in them. The models that changed themselves, `changed`, start afresh.
pub(crate) fn carry_model_animations(
    fresh: &mut Vec<GpuModelAnimationDrawable>,
    shown: &[GpuModelAnimationDrawable],
    drawables: &[GpuModelDrawableInfo],
    changed: &[usize],
) {
    for shown in shown {
        let Some(drawable) = shown
            .drawable_index
            .filter(|index| !changed.contains(index))
            .and_then(|index| drawables.get(index))
            .filter(|drawable| drawable.vertex_count != 0)
        else {
            continue;
        };
        let mut carried = GpuModelAnimationDrawable {
            vertex_base: drawable.vertex_base,
            vertex_count: drawable.vertex_count,
            parent_pose_drawable_index: drawable.parent_pose_drawable_index,
            ..shown.clone()
        };
        let place = fresh
            .iter_mut()
            .find(|fresh| fresh.drawable_index == shown.drawable_index);
        if let Some(place) = place {
            preserve_active_model_animation_origin(&mut carried.animation, &place.animation);
            *place = carried;
        } else {
            fresh.push(carried);
        }
    }
}

pub(crate) fn preserve_active_model_animation_origin(
    next: &mut ModelAnimationUpload,
    active: &ModelAnimationUpload,
) {
    if active.frame_position.is_some() {
        next.frame_position = active.frame_position;
    }
    if active.frame_aux_vector.is_some() {
        next.frame_aux_vector = active.frame_aux_vector;
    }
}

/// Captures the pose `drawable` shows at `animation_time_ms` so the next clip can fade in over
/// it. Returns `None` when the clip cannot be evaluated.
pub(crate) fn capture_model_pose_crossfade(
    drawable: &GpuModelAnimationDrawable,
    animation_time_ms: u64,
    scratch: &mut AnimationScratch,
) -> Option<ModelPoseCrossfade> {
    model_skin_matrices_blended(
        &drawable.animation,
        drawable.local_animation_time_ms(animation_time_ms),
        None,
        drawable.crossfade_at(animation_time_ms),
        scratch,
    )?;
    Some(ModelPoseCrossfade {
        from_locals: scratch.locals.clone(),
        start_time_ms: animation_time_ms,
        duration_ms: MODEL_MOTION_CROSSFADE_MS,
    })
}

pub(crate) fn apply_model_animation(
    vertices: &mut [ModelUploadVertex],
    vertex_base: u32,
    vertex_count: u32,
    animation: &ModelAnimationUpload,
    animation_time_ms: u64,
    scale: [f32; 3],
    lipsync: Option<ModelLipsyncSample>,
    crossfade: Option<(&[[f32; 12]], f32)>,
    scratch: &mut AnimationScratch,
) -> bool {
    if animation.bones.is_empty() || animation.base_vertices.is_empty() {
        return false;
    }
    let Some(skin_matrix_count) =
        model_skin_matrices_blended(animation, animation_time_ms, lipsync, crossfade, scratch)
    else {
        return false;
    };
    apply_model_animation_with_skin_matrices(
        vertices,
        vertex_base,
        vertex_count,
        animation,
        skin_matrix_count,
        scale,
        scratch,
    )
}

pub(crate) fn apply_model_animation_from_parent_pose(
    vertices: &mut [ModelUploadVertex],
    vertex_base: u32,
    vertex_count: u32,
    child_animation: &ModelAnimationUpload,
    parent_animation: &ModelAnimationUpload,
    parent_animation_time_ms: u64,
    scale: [f32; 3],
    parent_lipsync: Option<ModelLipsyncSample>,
    parent_crossfade: Option<(&[[f32; 12]], f32)>,
    scratch: &mut AnimationScratch,
) -> bool {
    if child_animation.bones.is_empty() || child_animation.base_vertices.is_empty() {
        return false;
    }
    let Some(parent_pose_count) = model_skin_matrices_blended(
        parent_animation,
        parent_animation_time_ms,
        parent_lipsync,
        parent_crossfade,
        scratch,
    ) else {
        return false;
    };
    let child_bone_count = child_animation.bones.len().min(parent_pose_count);
    if child_bone_count == 0 {
        return false;
    }
    // Attachment animation is not evaluated independently. Each child bone
    // starts from the already evaluated parent pose, then uses the child
    // model's own bind data. Mirror that here instead of relying on two
    // animation clocks to remain coincidentally synchronized.
    for index in 0..child_bone_count {
        let inverse_bind = child_animation.bones[index].rest_matrix_inverse;
        if !inverse_bind.iter().all(|value| value.is_finite()) {
            return false;
        }
        scratch.skin_matrices[index] = mat34_multiply(scratch.poses[index], inverse_bind);
    }
    apply_model_animation_with_skin_matrices(
        vertices,
        vertex_base,
        vertex_count,
        child_animation,
        child_bone_count,
        scale,
        scratch,
    )
}

pub(crate) fn apply_model_animation_with_skin_matrices(
    vertices: &mut [ModelUploadVertex],
    vertex_base: u32,
    vertex_count: u32,
    animation: &ModelAnimationUpload,
    skin_matrix_count: usize,
    scale: [f32; 3],
    scratch: &AnimationScratch,
) -> bool {
    let bone_count = animation.bones.len();
    let skin_matrices = &scratch.skin_matrices[..skin_matrix_count];

    let max_vertices = (vertex_count as usize).min(animation.base_vertices.len());
    if max_vertices == 0 {
        return false;
    }
    let turn = ModelTurn::of(animation.frame_aux_vector);
    for (local_index, base_vertex) in animation
        .base_vertices
        .iter()
        .take(max_vertices)
        .enumerate()
    {
        let Some(vertex) = vertices.get_mut(vertex_base as usize + local_index) else {
            continue;
        };
        let bone_index = base_vertex.bone_index as usize;
        if bone_index >= bone_count || bone_index >= skin_matrices.len() {
            continue;
        }

        let mut position = mat34_transform_point(skin_matrices[bone_index], base_vertex.position);
        let mut normal = mat34_transform_vector(skin_matrices[bone_index], base_vertex.normal);
        if base_vertex.can_blend_parent_bone
            && base_vertex.weight < 0.999
            && animation.bones[bone_index].parent_id >= 0
        {
            let parent = animation.bones[bone_index].parent_id as usize;
            if parent < skin_matrices.len() {
                let primary_weight = base_vertex.weight;
                let parent_weight = 1.0 - primary_weight;
                let parent_position =
                    mat34_transform_point(skin_matrices[parent], base_vertex.position);
                let parent_normal =
                    mat34_transform_vector(skin_matrices[parent], base_vertex.normal);
                position = add_vec3(
                    scale_vec3(position, primary_weight),
                    scale_vec3(parent_position, parent_weight),
                );
                normal = add_vec3(
                    scale_vec3(normal, primary_weight),
                    scale_vec3(parent_normal, parent_weight),
                );
            }
        }

        position = multiply_model_vec3(position, scale);
        normal = scaled_model_normal(normal, scale);

        let turned = turn.apply(position);
        vertex.position = animation
            .frame_position
            .map_or(turned, |place| add_vec3(turned, place));
        vertex.normal = turn.apply(normalize_vec3_or_zero(normal));
    }
    true
}

/// From how many models on it pays to have several threads pose them.
const MODELS_WORTH_SHARING_OUT: usize = 3;

/// A model about to be posed.
struct ModelPose<'a> {
    drawable: &'a GpuModelAnimationDrawable,
    /// The model whose pose it follows.
    parent: Option<&'a GpuModelAnimationDrawable>,
    lipsync: Option<ModelLipsyncSample>,
    scale: [f32; 3],
    vertices: &'a mut [ModelUploadVertex],
    scratch: &'a mut AnimationScratch,
}

impl ModelPose<'_> {
    /// Poses the model. Returns which vertices that changed.
    fn apply(self, animation_time_ms: u64) -> Option<(usize, usize)> {
        let (first, count) = (self.drawable.vertex_base, self.drawable.vertex_count);
        let posed = if let Some(parent) = self.parent {
            apply_model_animation_from_parent_pose(
                self.vertices,
                0,
                count,
                &self.drawable.animation,
                &parent.animation,
                parent.local_animation_time_ms(animation_time_ms),
                self.scale,
                self.lipsync,
                parent.crossfade_at(animation_time_ms),
                self.scratch,
            )
        } else {
            apply_model_animation(
                self.vertices,
                0,
                count,
                &self.drawable.animation,
                self.drawable.local_animation_time_ms(animation_time_ms),
                self.scale,
                self.lipsync,
                self.drawable.crossfade_at(animation_time_ms),
                self.scratch,
            )
        };
        posed.then(|| (first as usize, first.saturating_add(count) as usize))
    }
}

impl GpuSceneStaticResources {
    pub fn set_model_lipsync_for_thing_guid(
        &mut self,
        thing_guid: u32,
        sample: Option<ModelLipsyncSample>,
    ) {
        if let Some(sample) = sample {
            self.model_lipsync_samples.insert(thing_guid, sample);
        } else {
            self.model_lipsync_samples.remove(&thing_guid);
        }
    }

    pub fn model_animation_events_crossed(
        &self,
        previous_animation_time_ms: u64,
        animation_time_ms: u64,
        frozen_model_thing_guids: Option<&std::collections::BTreeSet<u32>>,
    ) -> Vec<(u32, u32)> {
        if animation_time_ms <= previous_animation_time_ms {
            return Vec::new();
        }

        let mut crossed = Vec::<(f64, u32, u32, usize)>::new();
        for drawable in &self.model_animation_drawables {
            let Some(drawable_index) = drawable.drawable_index else {
                continue;
            };
            let Some(model_drawable) = self
                .model_drawables
                .iter()
                .find(|model_drawable| model_drawable.drawable_index == drawable_index)
            else {
                continue;
            };
            if frozen_model_thing_guids
                .is_some_and(|guids| guids.contains(&model_drawable.thing_guid))
            {
                continue;
            }
            // What a thing holds or wears moves with a clip of its own, tagged like that of the
            // body. Only the body steps and strikes.
            let body = self
                .model_drawables
                .iter()
                .find(|other| other.thing_guid == model_drawable.thing_guid);
            if body.is_some_and(|body| body.drawable_index != drawable_index) {
                continue;
            }

            crossed.extend(
                model_animation_event_crossings(
                    &drawable.animation,
                    drawable.animation_start_time_ms,
                    drawable.animation_speed,
                    drawable.looping,
                    previous_animation_time_ms,
                    animation_time_ms,
                )
                .into_iter()
                .map(|(crossing_time_ms, tag_type, tag_index)| {
                    (
                        crossing_time_ms,
                        model_drawable.thing_guid,
                        tag_type,
                        tag_index,
                    )
                }),
            );
        }
        crossed.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.3.cmp(&b.3))
        });
        crossed
            .into_iter()
            .map(|(_, thing_guid, tag_type, _)| (thing_guid, tag_type))
            .collect()
    }

    pub fn model_bone_world_matrix_for_thing_guid(
        &mut self,
        thing_guid: u32,
        bone_index: usize,
        animation_time_ms: u64,
    ) -> Option<[f32; 12]> {
        let drawable_info = self
            .model_drawables
            .iter()
            .find(|drawable| drawable.thing_guid == thing_guid)?
            .clone();
        let animation = self
            .model_animation_drawables
            .iter()
            .find(|animation| animation.drawable_index == Some(drawable_info.drawable_index))?
            .clone();
        model_skin_matrices_blended(
            &animation.animation,
            animation.local_animation_time_ms(animation_time_ms),
            None,
            animation.crossfade_at(animation_time_ms),
            &mut self.model_animation_scratch,
        )?;
        let pose = *self.model_animation_scratch.poses.get(bone_index)?;
        Some(model_pose_world_matrix(
            pose,
            drawable_info.current_scale,
            animation.animation.frame_position,
            animation.animation.frame_aux_vector,
        ))
    }

    pub fn update_model_animations(
        &mut self,
        queue: &crate::FrameQueue,
        animation_time_ms: u64,
        active_model_drawables: Option<&BTreeSet<usize>>,
        frozen_model_thing_guids: Option<&BTreeSet<u32>>,
    ) -> bool {
        if self.model_animation_drawables.is_empty() {
            return false;
        }
        let Some(model_vertex_buffer) = self.buffers.model_vertex.as_ref() else {
            return false;
        };

        let animations = &self.model_animation_drawables;
        let info = |drawable: &GpuModelAnimationDrawable| {
            let index = drawable.drawable_index?;
            self.model_drawables.get(index)
        };
        let lipsync = |drawable: &GpuModelAnimationDrawable| {
            let sample = self.model_lipsync_samples.get(&info(drawable)?.thing_guid);
            sample.copied()
        };
        let mut due = animations
            .iter()
            .filter(|drawable| {
                let unseen = active_model_drawables
                    .zip(drawable.drawable_index)
                    .is_some_and(|(active, index)| !active.contains(&index));
                let frozen = frozen_model_thing_guids
                    .zip(info(drawable))
                    .is_some_and(|(frozen, info)| frozen.contains(&info.thing_guid));
                !unseen && !frozen
            })
            .collect::<Vec<_>>();
        due.sort_by_key(|drawable| drawable.vertex_base);
        if self.model_animation_scratches.len() < due.len() {
            self.model_animation_scratches
                .resize_with(due.len(), Default::default);
        }

        // Every model has vertices of its own, so that all can be posed at the same time.
        let mut poses = Vec::with_capacity(due.len());
        let mut rest = self.model_vertices.as_mut_slice();
        let mut rest_start = 0usize;
        for (drawable, scratch) in due.into_iter().zip(&mut self.model_animation_scratches) {
            let start = drawable.vertex_base as usize;
            let end = start.saturating_add(drawable.vertex_count as usize);
            let Some(before) = start.checked_sub(rest_start) else {
                continue;
            };
            let Some((vertices, after)) = rest
                .split_at_mut_checked(before)
                .and_then(|(_, rest)| rest.split_at_mut_checked(end - start))
            else {
                break;
            };
            (rest, rest_start) = (after, end);
            let parent = drawable.parent_pose_drawable_index.and_then(|parent| {
                animations
                    .iter()
                    .find(|candidate| candidate.drawable_index == Some(parent))
            });
            poses.push(ModelPose {
                drawable,
                parent,
                lipsync: lipsync(parent.unwrap_or(drawable)),
                scale: info(drawable).map_or([1.0; 3], |info| info.current_scale),
                vertices,
                scratch,
            });
        }
        let pose = |pose: ModelPose| pose.apply(animation_time_ms);
        let mut ranges = if poses.len() < MODELS_WORTH_SHARING_OUT {
            poses.into_iter().filter_map(pose).collect::<Vec<_>>()
        } else {
            poses.into_par_iter().filter_map(pose).collect::<Vec<_>>()
        };

        if ranges.is_empty() {
            return false;
        }
        write_model_vertex_ranges(
            queue,
            model_vertex_buffer,
            &self.model_vertices,
            &mut ranges,
        );
        self.outdate_silhouette_shadows_of_vertices(&ranges);
        true
    }

    pub fn set_model_animation_for_thing_guid(
        &mut self,
        queue: &crate::FrameQueue,
        thing_guid: u32,
        animation: ModelAnimationUpload,
        animation_time_ms: u64,
        speed: f32,
    ) -> bool {
        self.set_model_animation_for_thing_guid_with_looping(
            queue,
            thing_guid,
            animation,
            animation_time_ms,
            speed,
            true,
        )
    }

    pub fn set_model_animation_for_thing_guid_with_looping(
        &mut self,
        queue: &crate::FrameQueue,
        thing_guid: u32,
        animation: ModelAnimationUpload,
        animation_time_ms: u64,
        speed: f32,
        looping: bool,
    ) -> bool {
        let Some(drawable_info) = self
            .model_drawables
            .iter()
            .find(|drawable| drawable.thing_guid == thing_guid)
            .cloned()
        else {
            return false;
        };
        self.set_model_animation_for_drawable_info(
            queue,
            drawable_info,
            animation,
            animation_time_ms,
            animation_time_ms,
            speed,
            looping,
        )
    }

    pub fn set_model_animation_for_drawable_index(
        &mut self,
        queue: &crate::FrameQueue,
        drawable_index: usize,
        animation: ModelAnimationUpload,
        animation_time_ms: u64,
        speed: f32,
    ) -> bool {
        self.set_model_animation_for_drawable_index_with_looping(
            queue,
            drawable_index,
            animation,
            animation_time_ms,
            speed,
            true,
        )
    }

    pub fn set_model_animation_for_drawable_index_with_looping(
        &mut self,
        queue: &crate::FrameQueue,
        drawable_index: usize,
        animation: ModelAnimationUpload,
        animation_time_ms: u64,
        speed: f32,
        looping: bool,
    ) -> bool {
        let Some(drawable_info) = self
            .model_drawables
            .iter()
            .find(|drawable| drawable.drawable_index == drawable_index)
            .cloned()
        else {
            return false;
        };
        self.set_model_animation_for_drawable_info(
            queue,
            drawable_info,
            animation,
            animation_time_ms,
            animation_time_ms,
            speed,
            looping,
        )
    }

    /// Puts a clip back on a drawable as it stood a while ago: it carries on from where it
    /// was at `animation_start_time_ms`'s offset, fading in over the pose shown now.
    pub fn resume_model_animation_for_drawable_index(
        &mut self,
        queue: &crate::FrameQueue,
        drawable_index: usize,
        animation: ModelAnimationUpload,
        animation_time_ms: u64,
        animation_start_time_ms: u64,
        speed: f32,
        looping: bool,
    ) -> bool {
        let Some(drawable_info) = self
            .model_drawables
            .iter()
            .find(|drawable| drawable.drawable_index == drawable_index)
            .cloned()
        else {
            return false;
        };
        // Coming back from an action always fades, whatever the clip asked when it began.
        let mut animation = animation;
        animation.no_fade_in = false;
        self.set_model_animation_for_drawable_info(
            queue,
            drawable_info,
            animation,
            animation_time_ms,
            animation_start_time_ms.min(animation_time_ms),
            speed,
            looping,
        )
    }

    /// Takes the clip a thing plays to `frame`, from where it carries on. Returns whether it
    /// plays any.
    pub fn move_model_animation_to_frame(
        &mut self,
        thing_guid: u32,
        frame: f32,
        animation_time_ms: u64,
    ) -> bool {
        let drawable_index = self
            .model_drawables
            .iter()
            .find(|drawable| drawable.thing_guid == thing_guid)
            .map(|drawable| drawable.drawable_index);
        let Some(drawable) = self
            .model_animation_drawables
            .iter_mut()
            .find(|drawable| drawable_index.is_some() && drawable.drawable_index == drawable_index)
        else {
            return false;
        };
        drawable.move_to_frame(frame, animation_time_ms);
        true
    }

    /// Starts a clip on a drawable at `animation_time_ms`, as if begun at
    /// `animation_start_time_ms`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn set_model_animation_for_drawable_info(
        &mut self,
        queue: &crate::FrameQueue,
        drawable_info: GpuModelDrawableInfo,
        mut animation: ModelAnimationUpload,
        animation_time_ms: u64,
        animation_start_time_ms: u64,
        speed: f32,
        looping: bool,
    ) -> bool {
        let Some(model_vertex_buffer) = self.buffers.model_vertex.as_ref() else {
            return false;
        };
        if drawable_info.vertex_count == 0 {
            return false;
        }
        let animation_speed = if speed.is_finite() && speed > 0.0 {
            speed
        } else {
            1.0
        };
        if let Some(drawable) = self
            .model_animation_drawables
            .iter_mut()
            .find(|drawable| drawable.drawable_index == Some(drawable_info.drawable_index))
        {
            preserve_active_model_animation_origin(&mut animation, &drawable.animation);
            let continues_same_loop = drawable.looping
                && looping
                && !animation.name.is_empty()
                && drawable
                    .animation
                    .name
                    .eq_ignore_ascii_case(&animation.name);
            if continues_same_loop {
                // Asking for the clip that is already looping keeps its phase; restarting it
                // would visibly jump the pose back to the first frame.
                let local_time_ms = drawable.local_animation_time_ms(animation_time_ms);
                drawable.animation = animation;
                drawable.animation_speed = animation_speed;
                drawable.animation_start_time_ms = animation_time_ms
                    .saturating_sub((local_time_ms as f32 / animation_speed) as u64);
            } else {
                // Skinned children follow the pose of their parent, so only top-level
                // drawables need a pose of their own to fade from.
                let crossfade =
                    if drawable.parent_pose_drawable_index.is_none() && !animation.no_fade_in {
                        capture_model_pose_crossfade(
                            drawable,
                            animation_time_ms,
                            &mut self.model_animation_scratch,
                        )
                    } else {
                        None
                    };
                drawable.animation = animation;
                drawable.animation_start_time_ms = animation_start_time_ms;
                drawable.animation_speed = animation_speed;
                drawable.looping = looping;
                drawable.crossfade = crossfade;
            }
        } else {
            self.model_animation_drawables
                .push(GpuModelAnimationDrawable {
                    vertex_base: drawable_info.vertex_base,
                    vertex_count: drawable_info.vertex_count,
                    drawable_index: Some(drawable_info.drawable_index),
                    parent_pose_drawable_index: drawable_info.parent_pose_drawable_index,
                    animation,
                    animation_start_time_ms,
                    animation_speed,
                    looping,
                    crossfade: None,
                });
        }
        let active = self
            .model_animation_drawables
            .iter()
            .find(|drawable| drawable.drawable_index == Some(drawable_info.drawable_index))
            .expect("animation drawable was inserted above")
            .clone();
        let parent = active.parent_pose_drawable_index.and_then(|parent_index| {
            self.model_animation_drawables
                .iter()
                .find(|candidate| candidate.drawable_index == Some(parent_index))
                .cloned()
        });
        let parent_lipsync = parent
            .as_ref()
            .and_then(|parent| parent.drawable_index)
            .and_then(|index| self.model_drawables.get(index))
            .and_then(|info| self.model_lipsync_samples.get(&info.thing_guid))
            .copied();
        let updated = if let Some(parent) = parent {
            apply_model_animation_from_parent_pose(
                &mut self.model_vertices,
                drawable_info.vertex_base,
                drawable_info.vertex_count,
                &active.animation,
                &parent.animation,
                parent.local_animation_time_ms(animation_time_ms),
                drawable_info.current_scale,
                parent_lipsync,
                parent.crossfade_at(animation_time_ms),
                &mut self.model_animation_scratch,
            )
        } else {
            apply_model_animation(
                &mut self.model_vertices,
                drawable_info.vertex_base,
                drawable_info.vertex_count,
                &active.animation,
                active.local_animation_time_ms(animation_time_ms),
                drawable_info.current_scale,
                None,
                active.crossfade_at(animation_time_ms),
                &mut self.model_animation_scratch,
            )
        };
        if !updated {
            return false;
        }
        let mut ranges = vec![(
            drawable_info.vertex_base as usize,
            drawable_info
                .vertex_base
                .saturating_add(drawable_info.vertex_count) as usize,
        )];
        write_model_vertex_ranges(
            queue,
            model_vertex_buffer,
            &self.model_vertices,
            &mut ranges,
        );
        self.outdate_silhouette_shadows_of_vertices(&ranges);
        true
    }

    pub(crate) fn translate_model_animation_origin(
        &mut self,
        drawable_index: usize,
        delta: glam::Vec3,
    ) {
        for animation in &mut self.model_animation_drawables {
            if animation.drawable_index != Some(drawable_index) {
                continue;
            }
            if let Some(position) = animation.animation.frame_position {
                animation.animation.frame_position =
                    Some((glam::Vec3::from_array(position) + delta).to_array());
            }
        }
    }

    pub(crate) fn rotate_model_animation_origin(
        &mut self,
        drawable_index: usize,
        pivot: [f32; 3],
        rotation_degrees: [f32; 3],
    ) {
        for animation in &mut self.model_animation_drawables {
            if animation.drawable_index != Some(drawable_index) {
                continue;
            }
            if let Some(position) = animation.animation.frame_position {
                animation.animation.frame_position =
                    Some(rotate_point_around_pivot(position, pivot, rotation_degrees));
            }
            if let Some(aux) = animation.animation.frame_aux_vector {
                animation.animation.frame_aux_vector = Some(
                    re_scene::thing_orientation_after_rotation(aux, rotation_degrees),
                );
            }
        }
    }
}
