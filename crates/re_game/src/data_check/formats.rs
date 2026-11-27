//! Per-format parse scans.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct TextTableScan {
    pub(crate) nls_files: usize,
    pub(crate) nls_entries: usize,
    pub(crate) ntx_files: usize,
    pub(crate) ntx_texts: usize,
    pub(crate) ntx_paragraphs: usize,
}

pub(crate) fn scan_text_tables(provider: &AssetProvider) -> Result<TextTableScan, DataError> {
    let mut scan = TextTableScan::default();
    for entry in provider.enumerate("Strings") {
        if entry.directory {
            continue;
        }
        let lower = entry.relative_path.to_ascii_lowercase();
        if lower.ends_with(".nls") {
            let blob = provider.open(&entry.relative_path, AssetClass::StringTable)?;
            let table = parse_nls(&entry.relative_path, &blob.bytes);
            scan.nls_files += 1;
            scan.nls_entries += table.entries.len();
        } else if lower.ends_with(".ntx") {
            let blob = provider.open(&entry.relative_path, AssetClass::StringTable)?;
            let table = parse_ntx(&entry.relative_path, &blob.bytes)?;
            scan.ntx_files += 1;
            scan.ntx_texts += table.texts.len();
            scan.ntx_paragraphs += table
                .texts
                .iter()
                .map(|text| text.paragraphs.len())
                .sum::<usize>();
        }
    }
    Ok(scan)
}

#[derive(Debug, Default)]
pub(crate) struct AiClassScan {
    pub(crate) nai_files: usize,
    pub(crate) nai_properties: usize,
    pub(crate) nai_disciplines: usize,
}

pub(crate) fn scan_ai_classes(provider: &AssetProvider) -> Result<AiClassScan, DataError> {
    let mut scan = AiClassScan::default();
    for entry in provider.enumerate("Misc\\AI") {
        if entry.directory {
            continue;
        }
        let lower = entry.relative_path.to_ascii_lowercase();
        if lower.ends_with(".nai") {
            let blob = provider.open(&entry.relative_path, AssetClass::Ai)?;
            let class = parse_nai(&entry.relative_path, &blob.bytes);
            scan.nai_files += 1;
            scan.nai_properties += class.properties.len();
            scan.nai_disciplines += class.disciplines.len();
        }
    }
    Ok(scan)
}

#[derive(Debug, Default)]
pub(crate) struct NilWorldScan {
    pub(crate) nil_files: usize,
    pub(crate) nil_sectors: usize,
    pub(crate) nil_surfaces: usize,
    pub(crate) nil_materials: usize,
    pub(crate) nil_lightmaps: usize,
    pub(crate) nil_lightmap_pixels: u64,
    pub(crate) nil_lightmap_rgba_bytes: u64,
}

pub(crate) fn scan_nil_worlds(provider: &AssetProvider) -> Result<NilWorldScan, DataError> {
    let mut scan = NilWorldScan::default();
    for entry in provider.enumerate("Levels") {
        if entry.directory {
            continue;
        }
        let lower = entry.relative_path.to_ascii_lowercase();
        if lower.ends_with(".nil") {
            let blob = provider.open(&entry.relative_path, AssetClass::Level)?;
            let world = parse_nil(&entry.relative_path, &blob.bytes)?;
            let lightmap_images = build_nil_lightmap_images(&world)?;
            scan.nil_files += 1;
            scan.nil_sectors += world.sectors.len();
            scan.nil_surfaces += world
                .sectors
                .iter()
                .map(|sector| sector.surfaces.len())
                .sum::<usize>();
            scan.nil_materials += world.materials.len();
            scan.nil_lightmaps += world.lightmaps.len();
            scan.nil_lightmap_pixels += world
                .lightmaps
                .iter()
                .map(|lightmap| lightmap.rgb565_pixels.len() as u64)
                .sum::<u64>();
            scan.nil_lightmap_rgba_bytes += lightmap_images
                .iter()
                .map(|image| image.rgba_pixels.len() as u64)
                .sum::<u64>();
        }
    }
    Ok(scan)
}

#[derive(Debug, Default)]
pub(crate) struct MotionSetScan {
    pub(crate) nms_files: usize,
    pub(crate) nms_motions: usize,
    pub(crate) nms_tags: usize,
    pub(crate) nms_mouths: usize,
}

pub(crate) fn scan_motion_sets(provider: &AssetProvider) -> Result<MotionSetScan, DataError> {
    let mut scan = MotionSetScan::default();
    for entry in provider.enumerate("3D\\Motions") {
        if entry.directory {
            continue;
        }
        let lower = entry.relative_path.to_ascii_lowercase();
        if lower.ends_with(".nms") {
            let blob = provider.open(&entry.relative_path, AssetClass::Motion)?;
            let set = parse_nms(&entry.relative_path, &blob.bytes)?;
            scan.nms_files += 1;
            scan.nms_motions += set.motions.len();
            scan.nms_tags += set.tags.len();
            scan.nms_mouths += set.mouths.len();
        }
    }
    Ok(scan)
}

#[derive(Debug, Default)]
pub(crate) struct NodModelScan {
    pub(crate) nod_files: usize,
    pub(crate) nod_materials: usize,
    pub(crate) nod_bones: usize,
    pub(crate) nod_meshes: usize,
    pub(crate) nod_vertices: usize,
    pub(crate) nod_faces: usize,
    pub(crate) nod_groups: usize,
    pub(crate) nod_lod_models: usize,
    pub(crate) nod_static_models: usize,
    pub(crate) nod_weighted_vertices: usize,
    pub(crate) nod_invalid_refs: usize,
}

pub(crate) fn scan_nod_models(provider: &AssetProvider) -> Result<NodModelScan, DataError> {
    let mut entries = Vec::new();
    enumerate_recursive(provider, "3D\\Models", &mut entries);

    let mut scan = NodModelScan::default();
    for entry in entries {
        if entry.directory {
            continue;
        }
        let lower = entry.relative_path.to_ascii_lowercase();
        if !lower.ends_with(".nod") {
            continue;
        }

        let blob = provider.open(&entry.relative_path, AssetClass::Model)?;
        let model = parse_nod(&entry.relative_path, &blob.bytes)?;
        scan.nod_files += 1;
        scan.nod_materials += model.materials.len();
        scan.nod_bones += model.bones.len();
        scan.nod_meshes += model.mesh_names.len();
        scan.nod_vertices += model.vertices.len();
        scan.nod_faces += model.faces.len();
        scan.nod_groups += model.groups.len();
        if model.has_lod() {
            scan.nod_lod_models += 1;
        }
        if model.is_static() {
            scan.nod_static_models += 1;
        }

        scan.nod_weighted_vertices += model
            .vertices
            .iter()
            .filter(|vertex| vertex.weight < 0.999)
            .count();
        scan.nod_invalid_refs += count_invalid_nod_refs(&model);
    }
    Ok(scan)
}

pub(crate) fn count_invalid_nod_refs(model: &re_formats::NodModel) -> usize {
    let mut invalid = 0usize;

    for bone in &model.bones {
        invalid += bone
            .rest_matrix_inverse
            .values
            .iter()
            .filter(|value| !value.is_finite())
            .count();
    }

    for vertex in &model.vertices {
        if !model.bones.is_empty() && usize::from(vertex.bone_num) >= model.bones.len() {
            invalid += 1;
        }
    }

    let mut group_vertices = 0usize;
    let mut group_faces = 0usize;
    for group in &model.groups {
        group_vertices += usize::from(group.num_vertices);
        group_faces += usize::from(group.num_faces);

        if group.material_id >= 0 && group.material_id as usize >= model.materials.len() {
            invalid += 1;
        }
        if usize::from(group.mesh_num) >= model.mesh_names.len() {
            invalid += 1;
        }
        if !model.bones.is_empty() && usize::from(group.bone_num) >= model.bones.len() {
            invalid += 1;
        }

        let first_face = group.first_face as usize;
        let last_face = first_face + usize::from(group.num_faces);
        if last_face <= model.faces.len() {
            for face in &model.faces[first_face..last_face] {
                invalid += face
                    .vertex_indices
                    .iter()
                    .filter(|index| **index >= group.num_vertices)
                    .count();
            }
        } else {
            invalid += usize::from(group.num_faces);
        }

        if model.has_lod()
            && group.first_vertex as usize + usize::from(group.num_vertices)
                <= model.lod_collapse_indices.len()
        {
            for local in group.min_vertices..group.num_vertices {
                let collapse =
                    model.lod_collapse_indices[group.first_vertex as usize + local as usize];
                if collapse >= local {
                    invalid += 1;
                }
            }
        }
    }

    if group_vertices != model.vertices.len() {
        invalid += 1;
    }
    if group_faces != model.faces.len() {
        invalid += 1;
    }

    invalid
}

pub(crate) fn enumerate_recursive(
    provider: &AssetProvider,
    directory: impl AsRef<str>,
    out: &mut Vec<AssetDirectoryEntry>,
) {
    for entry in provider.enumerate(directory.as_ref()) {
        if entry.directory {
            enumerate_recursive(provider, &entry.relative_path, out);
        }
        out.push(entry);
    }
}

#[derive(Debug, Default)]
pub(crate) struct NadAnimationScan {
    pub(crate) nad_files: usize,
    pub(crate) nad_version2: usize,
    pub(crate) nad_version3: usize,
    pub(crate) nad_tracks: usize,
    pub(crate) nad_rotation_tracks: usize,
    pub(crate) nad_translation_tracks: usize,
    pub(crate) nad_scale_tracks: usize,
    pub(crate) nad_keys: usize,
    pub(crate) nad_tags: usize,
    pub(crate) nad_invalid_refs: usize,
}

pub(crate) fn scan_nad_animations(provider: &AssetProvider) -> Result<NadAnimationScan, DataError> {
    let mut scan = NadAnimationScan::default();
    for entry in provider.enumerate("3D\\Anims") {
        if entry.directory {
            continue;
        }
        let lower = entry.relative_path.to_ascii_lowercase();
        if !lower.ends_with(".nad") {
            continue;
        }

        let blob = provider.open(&entry.relative_path, AssetClass::Anim)?;
        let animation = parse_nad(&entry.relative_path, &blob.bytes)?;
        scan.nad_files += 1;
        if animation.version == 2 {
            scan.nad_version2 += 1;
        } else if animation.version == 3 {
            scan.nad_version3 += 1;
        }
        if !animation.duration_frames.is_finite() {
            scan.nad_invalid_refs += 1;
        }
        scan.nad_tracks += animation.tracks.len();
        scan.nad_tags += animation.tags.len();

        let mut inferred_bone_count = 0u32;
        for track in &animation.tracks {
            inferred_bone_count = inferred_bone_count.max(track.bone_index + 1);
            match track.track_type {
                NAD_TRACK_ROTATION => scan.nad_rotation_tracks += 1,
                NAD_TRACK_TRANSLATION => scan.nad_translation_tracks += 1,
                NAD_TRACK_SCALE => scan.nad_scale_tracks += 1,
                _ => scan.nad_invalid_refs += 1,
            }

            let mut previous_frame = -1.0f32;
            for key in &track.keys {
                scan.nad_keys += 1;
                if key.frame < previous_frame {
                    scan.nad_invalid_refs += 1;
                }
                previous_frame = key.frame;
                if !key.frame.is_finite() || !finite_vec3(key.value) {
                    scan.nad_invalid_refs += 1;
                }
            }
        }

        for tag in &animation.tags {
            if !tag.frame.is_finite() {
                scan.nad_invalid_refs += 1;
            }
        }

        let sample_frame = if animation.duration_frames > 0.0 {
            animation.duration_frames * 0.5
        } else {
            0.0
        };
        match sample_nad_animation_pose(&animation, inferred_bone_count, sample_frame) {
            Ok((rotations, translations)) => {
                if rotations.iter().any(|value| !finite_vec3(*value))
                    || translations.iter().any(|value| !finite_vec3(*value))
                {
                    scan.nad_invalid_refs += 1;
                }
            }
            Err(_) => scan.nad_invalid_refs += 1,
        }
    }
    Ok(scan)
}

pub(crate) fn finite_vec3(value: re_core::Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

pub(crate) fn enumerate_asset_tree(
    provider: &AssetProvider,
    directory: &str,
) -> Vec<AssetDirectoryEntry> {
    let mut out = Vec::new();
    let mut stack = vec![directory.to_owned()];
    while let Some(dir) = stack.pop() {
        for entry in provider.enumerate(&dir) {
            if entry.directory {
                stack.push(entry.relative_path.clone());
            }
            out.push(entry);
        }
    }
    out.sort_by(|left, right| {
        normalize_asset_path(&left.relative_path).cmp(&normalize_asset_path(&right.relative_path))
    });
    out
}
