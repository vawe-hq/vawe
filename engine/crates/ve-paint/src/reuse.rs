//! Whether two scenes draw the same pixels, so one texture serves both.

use vello::low_level::vello_encoding::{Encoding, Patch};

/// True when `a` and `b` are the same scene bit for bit and `unchanged` says of the id of every image in `b` that the image
/// holds what it held when `a` was drawn. A scene with glyph runs never matches.
pub fn same_scene(a: &Encoding, b: &Encoding, unchanged: impl Fn(u64) -> bool) -> bool {
    let bits = |t: &vello::low_level::vello_encoding::Transform| t.matrix.map(f32::to_bits).into_iter().chain(t.translation.map(f32::to_bits));
    let (ra, rb) = (&a.resources, &b.resources);
    a.n_paths == b.n_paths
        && a.n_path_segments == b.n_path_segments
        && a.n_clips == b.n_clips
        && a.n_open_clips == b.n_open_clips
        && a.flags == b.flags
        && a.path_tags == b.path_tags
        && a.path_data == b.path_data
        && a.draw_tags == b.draw_tags
        && a.draw_data == b.draw_data
        && a.transforms.len() == b.transforms.len()
        && a.transforms.iter().zip(&b.transforms).all(|(x, y)| bits(x).eq(bits(y)))
        && a.styles.len() == b.styles.len()
        && a.styles.iter().zip(&b.styles).all(|(x, y)| x.flags_and_miter_limit == y.flags_and_miter_limit && x.line_width.to_bits() == y.line_width.to_bits())
        && ra.glyph_runs.is_empty()
        && rb.glyph_runs.is_empty()
        && ra.glyphs.is_empty()
        && rb.glyphs.is_empty()
        && ra.normalized_coords.is_empty()
        && rb.normalized_coords.is_empty()
        && format!("{:?}", ra.color_stops) == format!("{:?}", rb.color_stops)
        && ra.patches.len() == rb.patches.len()
        && ra.patches.iter().zip(&rb.patches).all(|(x, y)| same_patch(x, y, &unchanged))
}

fn same_patch(a: &Patch, b: &Patch, unchanged: &impl Fn(u64) -> bool) -> bool {
    match (a, b) {
        (
            Patch::Ramp { draw_data_offset: o1, stops: s1, extend: e1, interpolation_alpha_space: i1 },
            Patch::Ramp { draw_data_offset: o2, stops: s2, extend: e2, interpolation_alpha_space: i2 },
        ) => o1 == o2 && s1 == s2 && format!("{e1:?}{i1:?}") == format!("{e2:?}{i2:?}"),
        (Patch::GlyphRun { index: i1 }, Patch::GlyphRun { index: i2 }) => i1 == i2,
        (Patch::Image { draw_data_offset: o1, image: m1 }, Patch::Image { draw_data_offset: o2, image: m2 }) => {
            o1 == o2
                && m1.data.id() == m2.data.id()
                && unchanged(m2.data.id())
                && (m1.width, m1.height) == (m2.width, m2.height)
                && format!("{:?}{:?}", m1.format, m1.alpha_type) == format!("{:?}{:?}", m2.format, m2.alpha_type)
        }
        _ => false,
    }
}
