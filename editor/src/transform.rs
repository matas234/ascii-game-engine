use std::collections::BTreeSet;

use engine::glam::{Vec2, Vec3};
use engine::{ArtFrame, ArtGlyph, Glyph, centre_bounds};

use crate::mirror::mirror_horizontal;

/// Selected glyphs, by id, so a selection means the same glyphs in every frame.
pub type Selection = BTreeSet<u32>;

fn selected<'a>(
    frame: &'a ArtFrame,
    ids: &'a Selection,
) -> impl Iterator<Item = &'a ArtGlyph> {
    frame
        .glyphs
        .iter()
        .filter(|art_glyph| ids.contains(&art_glyph.id))
}

fn selected_mut<'a>(
    frame: &'a mut ArtFrame,
    ids: &'a Selection,
) -> impl Iterator<Item = &'a mut ArtGlyph> {
    frame
        .glyphs
        .iter_mut()
        .filter(|art_glyph| ids.contains(&art_glyph.id))
}

/// Moves glyphs across the canvas. z stays, so the frame keeps its layer order.
pub fn move_glyphs(frame: &mut ArtFrame, ids: &Selection, delta: Vec2) {
    for art_glyph in selected_mut(frame, ids) {
        art_glyph.glyph.position += delta.extend(0.0);
    }
}

pub fn shift_all(frame: &mut ArtFrame, delta: Vec2) {
    for art_glyph in &mut frame.glyphs {
        art_glyph.glyph.position += delta.extend(0.0);
    }
}

/// Mirrors glyphs left to right around the vertical line at `axis_x`.
pub fn flip_glyphs(frame: &mut ArtFrame, ids: &Selection, axis_x: f32) {
    for art_glyph in selected_mut(frame, ids) {
        flip_glyph(&mut art_glyph.glyph, axis_x);
    }
}

pub fn flip_all(frame: &mut ArtFrame, axis_x: f32) {
    for art_glyph in &mut frame.glyphs {
        flip_glyph(&mut art_glyph.glyph, axis_x);
    }
}

fn flip_glyph(glyph: &mut Glyph, axis_x: f32) {
    glyph.position.x = 2.0 * axis_x - glyph.position.x;
    glyph.character = mirror_horizontal(glyph.character);
    glyph.rotation = -glyph.rotation;
}

/// Ids of glyphs whose centres lie in the box between two corners.
pub fn ids_in_box(frame: &ArtFrame, corner: Vec2, other_corner: Vec2) -> Selection {
    let (minimum, maximum) = (corner.min(other_corner), corner.max(other_corner));
    frame
        .glyphs
        .iter()
        .filter(|art_glyph| {
            let centre = art_glyph.glyph.position.truncate();
            centre.cmpge(minimum).all() && centre.cmple(maximum).all()
        })
        .map(|art_glyph| art_glyph.id)
        .collect()
}

/// The box around the selected glyphs' centres.
pub fn bounds(frame: &ArtFrame, ids: &Selection) -> Option<(Vec2, Vec2)> {
    centre_bounds(selected(frame, ids))
}

/// Copies of the selected glyphs in frame order, placed relative to the first
/// one, so pasting at a grid cell keeps them on the grid.
pub fn copy_glyphs(frame: &ArtFrame, ids: &Selection) -> Vec<Glyph> {
    let glyphs: Vec<Glyph> = selected(frame, ids)
        .map(|art_glyph| art_glyph.glyph)
        .collect();
    let Some(anchor) = glyphs.first().map(|glyph| glyph.position) else {
        return glyphs;
    };
    let anchor = Vec3::new(anchor.x, anchor.y, 0.0);
    glyphs
        .into_iter()
        .map(|glyph| Glyph {
            position: glyph.position - anchor,
            ..glyph
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_frames::frame;

    fn ids(list: &[u32]) -> Selection {
        list.iter().copied().collect()
    }

    #[test]
    fn moving_changes_only_selected_glyphs_and_keeps_z() {
        let mut frame = frame(&[
            ('a', Vec3::new(0.0, 0.0, 1.0)),
            ('b', Vec3::new(5.0, 0.0, 1.0)),
        ]);
        move_glyphs(&mut frame, &ids(&[1]), Vec2::new(1.0, 2.0));
        assert_eq!(frame.glyphs[0].glyph.position, Vec3::new(1.0, 2.0, 1.0));
        assert_eq!(frame.glyphs[1].glyph.position, Vec3::new(5.0, 0.0, 1.0));
    }

    #[test]
    fn flipping_mirrors_position_character_and_rotation() {
        let mut frame = frame(&[('/', Vec3::new(1.0, 3.0, 0.0))]);
        frame.glyphs[0].glyph.rotation = 0.5;
        flip_glyphs(&mut frame, &ids(&[1]), 2.0);
        let glyph = frame.glyphs[0].glyph;
        assert_eq!(glyph.position, Vec3::new(3.0, 3.0, 0.0));
        assert_eq!(glyph.character, '\\');
        assert_eq!(glyph.rotation, -0.5);
    }

    #[test]
    fn a_box_selects_the_glyphs_centred_inside_it() {
        let frame = frame(&[
            ('a', Vec3::new(0.0, 0.0, 0.0)),
            ('b', Vec3::new(2.0, 2.0, 0.0)),
        ]);
        let picked = ids_in_box(&frame, Vec2::new(1.0, 3.0), Vec2::new(-1.0, -1.0));
        assert_eq!(picked, ids(&[1]));
        assert_eq!(
            bounds(&frame, &ids(&[1, 2])),
            Some((Vec2::ZERO, Vec2::splat(2.0)))
        );
        assert_eq!(bounds(&frame, &ids(&[])), None);
    }

    #[test]
    fn copies_are_placed_relative_to_the_first_glyph() {
        let frame = frame(&[
            ('a', Vec3::new(1.0, 1.0, 0.0)),
            ('b', Vec3::new(2.0, 1.0, 2.0)),
        ]);
        let copies = copy_glyphs(&frame, &ids(&[1, 2]));
        assert_eq!(copies[0].position, Vec3::ZERO);
        assert_eq!(copies[1].position, Vec3::new(1.0, 0.0, 2.0));
    }
}
