use crate::Camera;
use crate::world::area::ScreenArea;
use glam::{Vec2, Vec3};

/// Where the camera sees a point: x and y across the screen in world units,
/// and z its distance towards the camera.
#[derive(Clone, Copy, Debug)]
pub struct ViewAxes {
    right: Vec3,
    up: Vec3,
    towards: Vec3,
}

impl ViewAxes {
    pub fn of(camera: &Camera) -> Self {
        let (right, up) = camera.screen_axes();
        Self {
            right,
            up,
            towards: camera.towards_camera(),
        }
    }

    pub fn towards(&self) -> Vec3 {
        self.towards
    }

    /// A world direction as seen on screen, y up, in world units.
    pub fn on_screen(&self, direction: Vec3) -> Vec2 {
        Vec2::new(direction.dot(self.right), direction.dot(self.up))
    }

    /// Back from `project`: a point from its place on screen and its
    /// distance towards the camera.
    pub fn unproject(&self, seen: Vec3) -> Vec3 {
        self.right * seen.x + self.up * seen.y + self.towards * seen.z
    }

    pub fn project(&self, point: Vec3) -> Vec3 {
        Vec3::new(
            point.dot(self.right),
            point.dot(self.up),
            point.dot(self.towards),
        )
    }
}

/// The nearest surface of a mesh in each small cell of the screen, like a
/// depth buffer, to hide points that other parts of the mesh cover.
pub struct DepthMap {
    axes: ViewAxes,
    cell: f32,
    origin: Vec2,
    columns: usize,
    rows: usize,
    nearest: Vec<f32>,
}

impl DepthMap {
    /// `cell` is the side of a cell in world units.
    pub fn new(triangles: &[[Vec3; 3]], axes: ViewAxes, cell: f32) -> Self {
        Self::within(triangles, axes, cell, ScreenArea::everywhere())
    }

    /// A map of `area` only, so its cost follows the screen and not the
    /// world. Points outside the area count as visible.
    pub fn within(
        triangles: &[[Vec3; 3]],
        axes: ViewAxes,
        cell: f32,
        area: ScreenArea,
    ) -> Self {
        let projected: Vec<[Vec3; 3]> = triangles
            .iter()
            .map(|corners| corners.map(|corner| axes.project(corner)))
            .filter(|seen| overlaps(seen, area))
            .collect();
        let points = projected.iter().flatten().map(|point| point.truncate());
        let (minimum, maximum) = points.fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(minimum, maximum), point| (minimum.min(point), maximum.max(point)),
        );
        let (minimum, maximum) = (minimum.max(area.low), maximum.min(area.high));
        let size = ((maximum - minimum) / cell).ceil().max(Vec2::ONE);
        let (columns, rows) = (size.x as usize + 1, size.y as usize + 1);
        let mut map = Self {
            axes,
            cell,
            origin: minimum,
            columns,
            rows,
            nearest: vec![f32::MIN; columns * rows],
        };
        for triangle in &projected {
            map.rasterise(triangle);
        }
        map
    }

    /// Whether nothing in the map is more than `bias` nearer the camera than
    /// `point`. The bias keeps a surface from hiding its own points.
    pub fn is_visible(&self, point: Vec3, bias: f32) -> bool {
        let projected = self.axes.project(point);
        match self.cell_of(projected.truncate()) {
            Some(index) => projected.z + bias >= self.nearest[index],
            None => true,
        }
    }

    fn cell_of(&self, point: Vec2) -> Option<usize> {
        let cell = ((point - self.origin) / self.cell).floor();
        let inside = cell.x >= 0.0 && cell.y >= 0.0;
        let (column, row) = (cell.x as usize, cell.y as usize);
        (inside && column < self.columns && row < self.rows)
            .then_some(row * self.columns + column)
    }

    fn cell_centre(&self, column: usize, row: usize) -> Vec2 {
        self.origin + (Vec2::new(column as f32, row as f32) + 0.5) * self.cell
    }

    /// Keeps the triangle's depth in every cell whose centre it covers, where
    /// it is nearer than what is there.
    fn rasterise(&mut self, [a, b, c]: &[Vec3; 3]) {
        let low = a.min(*b).min(*c).truncate();
        let high = a.max(*b).max(*c).truncate();
        let first = ((low - self.origin) / self.cell).floor().max(Vec2::ZERO);
        let last = ((high - self.origin) / self.cell).floor();
        let columns = first.x as usize..=(last.x as usize).min(self.columns - 1);
        let rows = first.y as usize..=(last.y as usize).min(self.rows - 1);
        let cells =
            rows.flat_map(|row| columns.clone().map(move |column| (column, row)));
        for (column, row) in cells {
            let centre = self.cell_centre(column, row);
            let Some(weights) = barycentric(centre, [*a, *b, *c]) else {
                continue;
            };
            let depth = a.z * weights.x + b.z * weights.y + c.z * weights.z;
            let nearest = &mut self.nearest[row * self.columns + column];
            *nearest = nearest.max(depth);
        }
    }
}

fn overlaps([a, b, c]: &[Vec3; 3], area: ScreenArea) -> bool {
    let low = a.min(*b).min(*c).truncate();
    let high = a.max(*b).max(*c).truncate();
    area.overlaps(low, high)
}

/// The point's weights for the triangle's corners, seen from the camera, or
/// `None` if the point is outside it or the triangle is edge-on.
pub fn barycentric(point: Vec2, [a, b, c]: [Vec3; 3]) -> Option<Vec3> {
    let (a, b, c) = (a.truncate(), b.truncate(), c.truncate());
    let area = (b - a).perp_dot(c - a);
    if area.abs() < f32::EPSILON {
        return None;
    }
    let weight_b = (point - a).perp_dot(c - a) / area;
    let weight_c = (b - a).perp_dot(point - a) / area;
    let weights = Vec3::new(1.0 - weight_b - weight_c, weight_b, weight_c);
    (weights.min_element() >= 0.0).then_some(weights)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight_down() -> ViewAxes {
        ViewAxes::of(&Camera::default())
    }

    /// A square of two triangles at height `z`, from -1 to 1 across.
    fn square(z: f32) -> [[Vec3; 3]; 2] {
        let corner = |x: f32, y: f32| Vec3::new(x, y, z);
        [
            [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0)],
            [corner(-1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)],
        ]
    }

    #[test]
    fn a_roof_hides_what_is_under_it_but_not_itself() {
        let mut triangles = square(2.0).to_vec();
        triangles.extend(square(0.0));
        let map = DepthMap::new(&triangles, straight_down(), 0.1);
        assert!(map.is_visible(Vec3::new(0.3, 0.2, 2.0), 0.05));
        assert!(!map.is_visible(Vec3::new(0.3, 0.2, 0.0), 0.05));
        assert!(
            map.is_visible(Vec3::new(5.0, 0.0, 0.0), 0.05),
            "outside the map"
        );
    }

    #[test]
    fn weights_are_none_outside_the_triangle() {
        let triangle = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let inside = barycentric(Vec2::new(0.25, 0.25), triangle).unwrap();
        assert!((inside - Vec3::new(0.5, 0.25, 0.25)).length() < 1e-6);
        assert!(barycentric(Vec2::new(1.0, 1.0), triangle).is_none());
    }
}
