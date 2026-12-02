use engine::glam::{Vec2, Vec4};
use engine::{ArtFrame, ArtGlyph, Glyph};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BrushMode {
    /// Changes the glyphs under the brush.
    Paint,
    /// Fills the brush's cells on its layer, adding glyphs where cells are empty.
    Draw,
    /// Removes the glyphs under the brush.
    Erase,
}

pub struct Brush {
    pub mode: BrushMode,
    /// In world units: 1 is one character tall.
    pub radius: f32,
    pub character: char,
    pub colour: Vec4,
    pub sets_character: bool,
    pub sets_colour: bool,
    /// The z of glyphs that Draw adds and fills.
    pub layer: f32,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            mode: BrushMode::Paint,
            radius: 1.0,
            character: '#',
            colour: Vec4::ONE,
            sets_character: true,
            sets_colour: true,
            layer: 0.0,
        }
    }
}

/// The character grid that Draw places new glyphs on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellGrid {
    pub origin: Vec2,
    pub cell_size: Vec2,
}

impl CellGrid {
    /// A grid through the frame's first glyph, so new glyphs line up with
    /// converted art.
    pub fn for_frame(frame: &ArtFrame, character_width: f32) -> Self {
        let origin = frame
            .glyphs
            .first()
            .map_or(Vec2::ZERO, |art_glyph| art_glyph.glyph.position.truncate());
        Self {
            origin,
            cell_size: Vec2::new(character_width, 1.0),
        }
    }

    pub fn nearest_cell(&self, point: Vec2) -> Vec2 {
        let steps = ((point - self.origin) / self.cell_size).round();
        self.origin + steps * self.cell_size
    }

    /// Centres of the cells within `radius` of `centre`, and always the nearest.
    fn cells_within(&self, centre: Vec2, radius: f32) -> Vec<Vec2> {
        let nearest = self.nearest_cell(centre);
        let reach = (Vec2::splat(radius) / self.cell_size).ceil().as_ivec2();
        let mut cells = vec![nearest];
        for row in -reach.y..=reach.y {
            for column in -reach.x..=reach.x {
                let cell =
                    nearest + self.cell_size * Vec2::new(column as f32, row as f32);
                if cell != nearest && cell.distance(centre) <= radius {
                    cells.push(cell);
                }
            }
        }
        cells
    }

    fn contains(&self, cell: Vec2, point: Vec2) -> bool {
        let offset = (point - cell).abs();
        offset.x < self.cell_size.x / 2.0 && offset.y < self.cell_size.y / 2.0
    }
}

impl Brush {
    /// Applies one dab at `centre`. New glyphs take ids from `next_id`.
    pub fn apply(
        &self,
        frame: &mut ArtFrame,
        centre: Vec2,
        grid: CellGrid,
        next_id: &mut u32,
    ) {
        let within = |art_glyph: &ArtGlyph| {
            art_glyph.glyph.position.truncate().distance(centre) <= self.radius
        };
        match self.mode {
            BrushMode::Paint => {
                for art_glyph in frame.glyphs.iter_mut().filter(|glyph| within(glyph)) {
                    self.paint(&mut art_glyph.glyph);
                }
            }
            BrushMode::Erase => frame.glyphs.retain(|glyph| !within(glyph)),
            BrushMode::Draw => {
                for cell in grid.cells_within(centre, self.radius) {
                    self.fill_cell(frame, grid, cell, next_id);
                }
            }
        }
    }

    pub fn paint(&self, glyph: &mut Glyph) {
        if self.sets_character {
            glyph.character = self.character;
        }
        if self.sets_colour {
            set_colour(glyph, self.colour);
        }
    }

    /// Paints the glyph in `cell` on the brush's layer, or adds one there.
    pub fn fill_cell(
        &self,
        frame: &mut ArtFrame,
        grid: CellGrid,
        cell: Vec2,
        next_id: &mut u32,
    ) {
        let on_cell = |art_glyph: &ArtGlyph| {
            art_glyph.glyph.position.z == self.layer
                && grid.contains(cell, art_glyph.glyph.position.truncate())
        };
        if let Some(existing) = frame.glyphs.iter_mut().find(|glyph| on_cell(glyph)) {
            self.paint(&mut existing.glyph);
            return;
        }
        let glyph = Glyph::new(self.character, cell.extend(self.layer), self.colour);
        insert_in_layer_order(
            frame,
            ArtGlyph {
                id: *next_id,
                glyph,
            },
        );
        *next_id += 1;
    }
}

/// Points to dab from the stroke's last dab to `point`, no further apart than
/// `spacing`, so a fast stroke leaves no gaps. The first dab of a stroke is
/// `point` itself.
pub fn dabs_between(last: Option<Vec2>, point: Vec2, spacing: f32) -> Vec<Vec2> {
    let Some(last) = last else {
        return vec![point];
    };
    let steps = (last.distance(point) / spacing).ceil().max(1.0) as u32;
    (1..=steps)
        .map(|step| last.lerp(point, step as f32 / steps as f32))
        .collect()
}

/// Sets the colour and the glow colour with it, as a new glyph has.
pub fn set_colour(glyph: &mut Glyph, colour: Vec4) {
    glyph.colour = colour;
    glyph.glow_colour = colour.truncate();
}

/// Removes the glyphs in `cell` on `layer`.
pub fn clear_cell(frame: &mut ArtFrame, grid: CellGrid, cell: Vec2, layer: f32) {
    frame.glyphs.retain(|art_glyph| {
        let position = art_glyph.glyph.position;
        position.z != layer || !grid.contains(cell, position.truncate())
    });
}

/// Glyphs must not go down in z within a frame, so the new one goes after the
/// last glyph on its layer.
pub fn insert_in_layer_order(frame: &mut ArtFrame, art_glyph: ArtGlyph) {
    let z = art_glyph.glyph.position.z;
    let index = frame
        .glyphs
        .partition_point(|other| other.glyph.position.z <= z);
    frame.glyphs.insert(index, art_glyph);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use engine::glam::Vec3;

    use super::*;

    const GRID: CellGrid = CellGrid {
        origin: Vec2::ZERO,
        cell_size: Vec2::new(0.5, 1.0),
    };

    fn frame(glyphs: &[(char, Vec3)]) -> ArtFrame {
        let glyphs = glyphs
            .iter()
            .zip(1..)
            .map(|(&(character, position), id)| ArtGlyph {
                id,
                glyph: Glyph::new(character, position, Vec4::ONE),
            })
            .collect();
        ArtFrame {
            duration: Duration::from_millis(100),
            glyphs,
        }
    }

    fn brush(mode: BrushMode, radius: f32) -> Brush {
        Brush {
            mode,
            radius,
            character: 'x',
            colour: Vec4::new(1.0, 0.0, 0.0, 1.0),
            ..Brush::default()
        }
    }

    fn characters(frame: &ArtFrame) -> String {
        frame
            .glyphs
            .iter()
            .map(|glyph| glyph.glyph.character)
            .collect()
    }

    #[test]
    fn dabs_fill_the_gap_since_the_last_one() {
        assert_eq!(dabs_between(None, Vec2::ONE, 0.5), [Vec2::ONE]);
        let dabs = dabs_between(Some(Vec2::ZERO), Vec2::new(1.0, 0.0), 0.4);
        assert_eq!(dabs.len(), 3);
        assert_eq!(dabs[2], Vec2::new(1.0, 0.0));
        assert!(dabs.windows(2).all(|pair| pair[0].distance(pair[1]) <= 0.4));
    }

    #[test]
    fn paint_changes_only_glyphs_under_the_brush() {
        let mut frame = frame(&[('a', Vec3::ZERO), ('b', Vec3::new(3.0, 0.0, 0.0))]);
        let mut paint = brush(BrushMode::Paint, 1.0);
        paint.sets_colour = false;
        paint.apply(&mut frame, Vec2::ZERO, GRID, &mut 3);
        assert_eq!(characters(&frame), "xb");
        assert_eq!(frame.glyphs[0].glyph.colour, Vec4::ONE);
    }

    #[test]
    fn erase_removes_glyphs_under_the_brush() {
        let mut frame = frame(&[('a', Vec3::ZERO), ('b', Vec3::new(3.0, 0.0, 0.0))]);
        brush(BrushMode::Erase, 1.0).apply(&mut frame, Vec2::ZERO, GRID, &mut 3);
        assert_eq!(characters(&frame), "b");
    }

    #[test]
    fn draw_fills_empty_cells_and_repaints_full_ones() {
        let mut frame = frame(&[('a', Vec3::ZERO)]);
        let mut next_id = 2;
        brush(BrushMode::Draw, 0.5).apply(&mut frame, Vec2::ZERO, GRID, &mut next_id);
        assert_eq!(characters(&frame), "xxx");
        assert_eq!(next_id, 4);
        let mut xs: Vec<f32> =
            frame.glyphs.iter().map(|g| g.glyph.position.x).collect();
        xs.sort_by(f32::total_cmp);
        assert_eq!(xs, [-0.5, 0.0, 0.5]);
    }

    #[test]
    fn a_small_draw_brush_still_fills_the_nearest_cell() {
        let mut frame = frame(&[]);
        brush(BrushMode::Draw, 0.0).apply(
            &mut frame,
            Vec2::new(0.6, 0.2),
            GRID,
            &mut 1,
        );
        assert_eq!(frame.glyphs.len(), 1);
        assert_eq!(frame.glyphs[0].glyph.position, Vec3::new(0.5, 0.0, 0.0));
    }

    #[test]
    fn clearing_a_cell_removes_only_its_layer() {
        let mut frame = frame(&[('a', Vec3::ZERO), ('b', Vec3::new(0.1, 0.0, 1.0))]);
        clear_cell(&mut frame, GRID, Vec2::ZERO, 0.0);
        assert_eq!(characters(&frame), "b");
    }

    #[test]
    fn drawn_glyphs_keep_the_frame_in_layer_order() {
        let mut frame = frame(&[
            ('a', Vec3::new(5.0, 0.0, 0.0)),
            ('d', Vec3::new(5.0, 0.0, 2.0)),
        ]);
        let mut draw = brush(BrushMode::Draw, 0.0);
        draw.layer = 1.0;
        draw.apply(&mut frame, Vec2::ZERO, GRID, &mut 3);
        assert_eq!(characters(&frame), "axd");
    }
}
