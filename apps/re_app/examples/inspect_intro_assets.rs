use std::path::Path;

fn bounds(points: impl Iterator<Item = [f32; 3]>) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in points {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    (min, max)
}

fn main() -> anyhow::Result<()> {
    let game_data_arg = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: inspect_intro_assets <game folder>"))?;
    let game_data = Path::new(&game_data_arg);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, game_data)?;
    let mut cache = re_scene::RenderSceneBuildCache::new();
    let mut template_files = Vec::new();
    for entry in provider.enumerate("Misc\\Templates") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".not") {
            continue;
        }
        if let Ok(blob) = provider.open(&entry.relative_path, re_assets::AssetClass::Template)
            && let Ok(file) = re_formats::parse_not(&entry.relative_path, &blob.bytes)
        {
            template_files.push(file);
        }
    }
    if let Some(template) = re_formats::find_not_template(&template_files, "broadsword") {
        let modifiers = re_formats::flatten_not_template_modifiers(&template_files, template)?;
        for modifier in modifiers {
            println!(
                "broadsword modifier type=0x{:x} text={:?} payload={:02x?}",
                modifier.modifier_type, modifier.payload_string, modifier.payload
            );
        }
    }
    let intro_blob = provider.open("paths\\Intro1.ncp", re_assets::AssetClass::Misc)?;
    let intro_path = re_game::parse_camera_path(&intro_blob.bytes)?;
    let intro = intro_path
        .sample(intro_path.initial_distance())
        .expect("Intro1 initial sample");
    for (index, key) in intro_path.keyframes.iter().enumerate() {
        println!(
            "Intro1 key[{index}] distance={} angles0={:?}",
            key.cumulative_distance, key.angle_coefficients[0]
        );
    }
    let intro_forward =
        re_scene::thing_transform_vector_for_orientation(intro.angles_degrees, [0.0, 1.0, 0.0])
            .expect("Intro1 forward");
    let forward = glam::Vec3::from_array(intro_forward).normalize();
    let right = forward.cross(glam::Vec3::Z).normalize();
    let up = right.cross(forward).normalize();
    let sword_long = glam::Vec3::NEG_X;
    println!(
        "Intro1 position={:?} angles={:?} forward={:?} sword_screen=(right={}, up={})",
        intro.position,
        intro.angles_degrees,
        intro_forward,
        sword_long.dot(right),
        sword_long.dot(up),
    );
    let mut plan =
        re_scene::build_render_scene_plan_with_cache(&provider, "CNVT_3_1.nsd", &mut cache)?;
    let base_plan =
        re_scene::build_render_scene_plan_with_cache(&provider, "P1_CNVT.nsd", &mut cache)?;
    for (layer, layer_plan) in [("base", &base_plan), ("overlay", &plan)] {
        for drawable in &layer_plan.drawables {
            if drawable.model_name.to_ascii_lowercase().contains("sword") {
                println!(
                    "{layer} sword drawable thing_index={} guid={} model={} position={:?} aux={:?}",
                    drawable.thing_index,
                    drawable.thing_guid,
                    drawable.model_name,
                    drawable.frame_position,
                    drawable.frame_aux_vector,
                );
            }
        }
    }
    let sword = plan
        .drawables
        .iter()
        .find(|drawable| drawable.model_name.eq_ignore_ascii_case("swordBroad.nod"))
        .expect("broadsword drawable");

    let scene_bytes = provider.open("CNVT_3_1.nsd", re_assets::AssetClass::Scene)?;
    let raw_scene = re_formats::parse_nsd("CNVT_3_1.nsd", &scene_bytes.bytes)?;
    let raw_sword = &raw_scene.things[sword.thing_index];
    println!("sword thing_index={}", sword.thing_index);
    println!("raw sword frame_count={}", raw_sword.frame_count);
    for (index, record) in raw_sword.template_records.iter().enumerate() {
        let vec3 = [
            f32::from_le_bytes(record.payload[0..4].try_into().unwrap()),
            f32::from_le_bytes(record.payload[4..8].try_into().unwrap()),
            f32::from_le_bytes(record.payload[8..12].try_into().unwrap()),
        ];
        println!(
            "raw sword template[{index}] type={} text={:?} vec3={vec3:?} payload={:02x?}",
            record.record_type, record.payload_string, record.payload
        );
    }
    for (index, frame) in raw_sword.frames.iter().enumerate() {
        println!(
            "raw sword frame[{index}] aux={:?} pos={:?}",
            [frame.aux_vector.x, frame.aux_vector.y, frame.aux_vector.z],
            [frame.position.x, frame.position.y, frame.position.z]
        );
    }

    let local = bounds(sword.geometry.vertices.iter().map(|vertex| vertex.position));
    let rotation = sword.frame_aux_vector.unwrap_or([0.0; 3]);
    let position = sword.frame_position.unwrap_or([0.0; 3]);
    let world = bounds(sword.geometry.vertices.iter().filter_map(|vertex| {
        let rotated = re_scene::thing_transform_vector_for_orientation(rotation, vertex.position)?;
        Some([
            rotated[0] + position[0],
            rotated[1] + position[1],
            rotated[2] + position[2],
        ])
    }));
    println!(
        "sword frame_position={position:?} frame_aux={rotation:?} local_bounds={local:?} world_bounds={world:?}"
    );
    let upload = re_scene::build_scene_upload(&plan);
    let uploaded_sword = upload
        .drawables
        .iter()
        .find(|drawable| drawable.thing_index == sword.thing_index)
        .expect("uploaded sword drawable");
    println!(
        "sword upload_bounds={:?} animation={} upload_aux={:?}",
        bounds(uploaded_sword.vertices.iter().map(|vertex| vertex.position)),
        uploaded_sword.animation.is_some(),
        uploaded_sword.frame_aux_vector,
    );
    let sword_blob = provider.open("swordBroad.nod", re_assets::AssetClass::Model)?;
    let sword_model = re_formats::parse_nod("swordBroad.nod", &sword_blob.bytes)?;
    println!(
        "sword model flags=0x{:x} bones={} groups={}",
        sword_model.flags,
        sword_model.bones.len(),
        sword_model.groups.len(),
    );
    for (index, bone) in sword_model.bones.iter().enumerate() {
        println!(
            "sword bone[{index}] parent={} child={} sibling={} rest_translate={:?} rest_inv={:?}",
            bone.parent_id,
            bone.child_id,
            bone.sibling_id,
            [
                bone.rest_translate.x,
                bone.rest_translate.y,
                bone.rest_translate.z
            ],
            bone.rest_matrix_inverse.values,
        );
    }
    let christof_blob = provider.open("christof.nod", re_assets::AssetClass::Model)?;
    let christof_model = re_formats::parse_nod("christof.nod", &christof_blob.bytes)?;
    println!(
        "christof local_bounds={:?}",
        bounds(christof_model.vertices.iter().map(|vertex| [
            vertex.position.x,
            vertex.position.y,
            vertex.position.z,
        ]))
    );
    let xyz = glam::Mat3::from_euler(
        glam::EulerRot::XYZ,
        rotation[0].to_radians(),
        rotation[1].to_radians(),
        rotation[2].to_radians(),
    );
    let xyz_world = bounds(sword.geometry.vertices.iter().map(|vertex| {
        let rotated = (xyz * glam::Vec3::from_array(vertex.position)).to_array();
        [
            rotated[0] + position[0],
            rotated[1] + position[1],
            rotated[2] + position[2],
        ]
    }));
    println!("sword xyz_world_bounds={xyz_world:?}");
    for order in [
        glam::EulerRot::XYZ,
        glam::EulerRot::XZY,
        glam::EulerRot::YXZ,
        glam::EulerRot::YZX,
        glam::EulerRot::ZXY,
        glam::EulerRot::ZYX,
    ] {
        let matrix = glam::Mat3::from_euler(
            order,
            rotation[0].to_radians(),
            rotation[1].to_radians(),
            rotation[2].to_radians(),
        );
        let b = bounds(sword.geometry.vertices.iter().map(|vertex| {
            let rotated = (matrix * glam::Vec3::from_array(vertex.position)).to_array();
            [
                rotated[0] + position[0],
                rotated[1] + position[1],
                rotated[2] + position[2],
            ]
        }));
        println!("sword order={order:?} bounds={b:?}");
    }

    re_scene::append_model_drawable_to_render_scene_plan_with_cache(
        &provider,
        &mut plan,
        &mut cache,
        9_999_000,
        9_999_000,
        None,
        Some(7),
        "christof",
        Some("Christof"),
        [116.0, 196.0, 0.0],
        [0.0, 0.0, 0.0],
    )?;
    re_scene::replace_model_drawable_in_render_scene_plan_with_cache(
        &provider,
        &mut plan,
        &mut cache,
        9_999_000,
        "christof_wounded.nod",
    )?;
    let christof = plan
        .drawables
        .iter()
        .find(|drawable| drawable.thing_guid == 9_999_000)
        .expect("synthetic Christof drawable");
    println!(
        "christof model={} motion_set={:?}",
        christof.model_name,
        christof.motion_set.as_ref().map(|set| (
            set.motion_set_name.clone(),
            set.motions
                .iter()
                .map(|motion| (motion.mode.clone(), motion.animation_name.clone()))
                .collect::<Vec<_>>()
        ))
    );
    Ok(())
}
