use engine::glam::{Vec2, Vec3};
use engine::world::material::Sample;
use engine::world::paint::{Paint, dirt_shade, in_cells, lit, turf_shade};

/// Whether a point on the ground lies on a ring around the origin.
pub fn on_ring(ground: Vec2, radius: f32, width: f32) -> bool {
    (ground.length() - radius).abs() < width / 2.0
}

/// Turf with a ring of dirt path through it.
pub struct Ground {
    pub turf: Vec3,
    pub dirt: Vec3,
    pub path_radius: f32,
    pub path_width: f32,
}

impl Ground {
    pub fn on_path(&self, ground: Vec2) -> bool {
        on_ring(ground, self.path_radius, self.path_width)
    }
}

impl Paint for Ground {
    fn colour(&self, sample: &Sample) -> Vec3 {
        let cells = in_cells(sample);
        let colour = match self.on_path(sample.position.truncate()) {
            true => self.dirt * dirt_shade(cells),
            false => self.turf * turf_shade(cells),
        };
        lit(colour, sample)
    }
}

#[cfg(test)]
mod tests {
    use engine::Camera;
    use engine::glam::Quat;
    use engine::world::occlusion::ViewAxes;

    use super::*;

    fn sample(position: Vec3) -> Sample<'static> {
        Sample {
            position,
            normal: Vec3::Z,
            uv: Vec2::ZERO,
            colour: Vec3::ONE,
            light: 1.0,
            time: 0.0,
            axes: ViewAxes::of(&Camera::default()),
            turn: Quat::IDENTITY,
            character_width: 0.5,
            actors: &[],
        }
    }

    #[test]
    fn the_path_is_dirt_and_the_rest_is_turf() {
        let ground = Ground {
            turf: Vec3::Y,
            dirt: Vec3::X,
            path_radius: 10.0,
            path_width: 2.0,
        };
        let on_path = ground.colour(&sample(Vec3::new(10.0, 0.0, 0.0)));
        let off_path = ground.colour(&sample(Vec3::new(3.0, 0.0, 0.0)));
        assert!(on_path.x > 0.0 && on_path.y == 0.0);
        assert!(off_path.y > 0.0 && off_path.x == 0.0);
    }
}
