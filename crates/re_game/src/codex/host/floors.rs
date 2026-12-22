//! What the floors of a scene are made of.
use super::*;

/// How far a thing may be above or below the floor it stands on.
const STANDING: f32 = 16.0;

/// The floors that can be walked on, in triangles, each with its material.
#[derive(Debug, Default)]
pub(crate) struct Floors {
    triangles: Vec<([[f32; 3]; 3], usize)>,
    materials: Vec<String>,
}

impl Floors {
    pub(crate) fn of(level: &re_scene::RenderLevelPlan) -> Self {
        let geometry = &level.geometry;
        let walked_on = |batch: &&re_scene::RenderLevelBatch| {
            batch.flags & re_scene::LEVEL_BATCH_WALKED_ON != 0
        };
        let mut triangles = Vec::new();
        for batch in geometry.batches.iter().filter(walked_on) {
            let indices = geometry.indices.iter().skip(batch.first_index as usize);
            let indices = indices.take(batch.index_count as usize);
            let corners = indices
                .filter_map(|&index| Some(geometry.vertices.get(index as usize)?.position))
                .collect::<Vec<_>>();
            for corners in corners.chunks_exact(3) {
                let corners = [corners[0], corners[1], corners[2]];
                triangles.push((corners, batch.material_index_raw as usize));
            }
        }
        Self {
            triangles,
            materials: level.material_names.clone(),
        }
    }

    /// The material of the floor nearest to `place`: `None` when there is no floor there, an
    /// empty name when it has no material.
    fn material_at(&self, place: [f32; 3]) -> Option<&str> {
        let away = |corners: &[[f32; 3]; 3]| {
            height_at(corners, place)
                .map(|height| (height - place[2]).abs())
                .filter(|away| *away <= STANDING)
        };
        let (_, material) = self
            .triangles
            .iter()
            .filter_map(|(corners, material)| Some((away(corners)?, *material)))
            .min_by(|(a, _), (b, _)| a.total_cmp(b))?;
        Some(self.materials.get(material).map_or("", String::as_str))
    }
}

/// How high a triangle lies over or under `place`, `None` beside it.
fn height_at([a, b, c]: &[[f32; 3]; 3], place: [f32; 3]) -> Option<f32> {
    let side = |p: &[f32; 3], q: &[f32; 3]| {
        (q[0] - p[0]) * (place[1] - p[1]) - (q[1] - p[1]) * (place[0] - p[0])
    };
    let parts = [side(b, c), side(c, a), side(a, b)];
    let whole: f32 = parts.iter().sum();
    let within = whole != 0.0 && parts.iter().all(|part| part * whole >= 0.0);
    within.then(|| (parts[0] * a[2] + parts[1] * b[2] + parts[2] * c[2]) / whole)
}

impl RuntimeCodexHost {
    pub(crate) fn seed_floors(&mut self, floors: std::sync::Arc<Floors>) {
        self.floors = floors;
    }

    /// The material of the floor a thing stands on.
    pub(crate) fn floor_material(&self, guid: i32) -> String {
        if !self.thing_kinds_by_guid.contains_key(&guid) {
            return "***ERR:Bad Thing***".into();
        }
        let places = self.thing_frame_positions_by_guid.get(&guid);
        let place = places.and_then(|places| places.first());
        let floor = place.and_then(|place| self.floors.material_at(place.map(f32::from_bits)));
        match floor {
            None => "***ERR:No Floor***".into(),
            Some("") => "***ERR:No Material***".into(),
            Some(material) => material.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_floor_under_the_feet_counts() {
        let floor = |z: f32| [[0.0, 0.0, z], [10.0, 0.0, z], [0.0, 10.0, z]];
        let floors = Floors {
            triangles: vec![(floor(0.0), 0), (floor(12.0), 1), (floor(100.0), 7)],
            materials: vec!["stone".into(), "wood".into()],
        };
        assert_eq!(floors.material_at([2.0, 2.0, 1.0]), Some("stone"));
        assert_eq!(floors.material_at([2.0, 2.0, 13.0]), Some("wood"));
        assert_eq!(floors.material_at([2.0, 2.0, 100.0]), Some(""));
        assert_eq!(floors.material_at([2.0, 2.0, 50.0]), None);
        assert_eq!(floors.material_at([8.0, 8.0, 0.0]), None);
    }
}
