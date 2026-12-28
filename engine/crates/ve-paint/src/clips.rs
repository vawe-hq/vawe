//! `mix-blend-mode` inside a plain clip. CSS clips without making a group, so a blended element sees what is under the clip; the
//! rasterizers draw a clip as a layer of its own, which starts empty. Each such clip moves inside the blended layer.

use crate::{BlendMode, DisplayItem, LayerParams};

enum Atom {
    Items(Vec<DisplayItem>),
    /// A blended layer, and what is drawn in it.
    Blend(Box<LayerParams>, Vec<DisplayItem>),
}

pub(crate) fn sink_into_blends(items: Vec<DisplayItem>) -> Vec<DisplayItem> {
    if !blends_in_a_clip(&items) {
        return items;
    }
    flatten(atoms(&mut items.into_iter()))
}

/// A `mix-blend-mode`. The other modes are masks, made with the layer they cut.
fn mixes(p: &LayerParams) -> bool {
    !matches!(p.blend, BlendMode::Normal | BlendMode::SourceIn | BlendMode::SourceOut | BlendMode::Xor | BlendMode::DestinationIn)
}

/// A layer that only moves or clips: what is blended in it reaches the backdrop.
fn is_transparent(p: &LayerParams) -> bool {
    let only = LayerParams { transform: p.transform, clip: p.clip.clone(), ..LayerParams::default() };
    *p == only
}

fn blends_in_a_clip(items: &[DisplayItem]) -> bool {
    let mut clipped = vec![false];
    for item in items {
        let above = clipped.last().copied().unwrap_or(false);
        match item {
            DisplayItem::PushLayer(p) if mixes(p) && above => return true,
            DisplayItem::PushLayer(p) => clipped.push(is_transparent(p) && (above || p.clip.is_some())),
            DisplayItem::PopLayer => drop(clipped.pop()),
            _ => {}
        }
    }
    false
}

/// The content up to the `PopLayer` that closes it.
fn atoms(items: &mut impl Iterator<Item = DisplayItem>) -> Vec<Atom> {
    let mut out = Vec::new();
    while let Some(item) = items.next() {
        match item {
            DisplayItem::PopLayer => break,
            DisplayItem::PushLayer(p) => {
                let inner = atoms(items);
                layer(p, inner).into_iter().for_each(|a| add(&mut out, a));
            }
            item => add(&mut out, Atom::Items(vec![item])),
        }
    }
    out
}

fn add(out: &mut Vec<Atom>, atom: Atom) {
    match (out.last_mut(), atom) {
        (Some(Atom::Items(run)), Atom::Items(more)) => run.extend(more),
        (_, atom) => out.push(atom),
    }
}

fn layer(p: LayerParams, inner: Vec<Atom>) -> Vec<Atom> {
    if mixes(&p) {
        let group = LayerParams { blend: p.blend, opacity: p.opacity, ..LayerParams::default() };
        let own = LayerParams { blend: BlendMode::Normal, opacity: 1.0, ..p };
        return vec![Atom::Blend(Box::new(group), wrap(own, flatten(inner)))];
    }
    if !is_transparent(&p) {
        return vec![Atom::Items(wrap(p, flatten(inner)))];
    }
    let wrapped = inner.into_iter().map(|a| match a {
        Atom::Items(items) => Atom::Items(wrap(p.clone(), items)),
        Atom::Blend(group, items) => Atom::Blend(group, wrap(p.clone(), items)),
    });
    wrapped.collect()
}

fn wrap(p: LayerParams, mut items: Vec<DisplayItem>) -> Vec<DisplayItem> {
    if p == LayerParams::default() {
        return items;
    }
    items.insert(0, DisplayItem::PushLayer(p));
    items.push(DisplayItem::PopLayer);
    items
}

fn flatten(atoms: Vec<Atom>) -> Vec<DisplayItem> {
    let runs = atoms.into_iter().flat_map(|a| match a {
        Atom::Items(items) => items,
        Atom::Blend(group, items) => wrap(*group, items),
    });
    runs.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Brush, Clip, CornerRadii};
    use ve_layout::Rect;

    fn rect(x: f32) -> Rect {
        Rect { x, y: 0.0, w: 10.0, h: 10.0 }
    }

    fn fill(x: f32) -> DisplayItem {
        DisplayItem::FillRect { rect: rect(x), radii: CornerRadii::default(), brush: Brush::Solid(ve_style::Rgba::BLACK) }
    }

    fn push(p: LayerParams) -> DisplayItem {
        DisplayItem::PushLayer(p)
    }

    fn clip(x: f32) -> LayerParams {
        LayerParams { clip: Some(Clip::Rect { rect: rect(x), radii: CornerRadii::default() }), ..LayerParams::default() }
    }

    fn multiply(opacity: f32) -> LayerParams {
        LayerParams { blend: BlendMode::Multiply, opacity, ..LayerParams::default() }
    }

    #[test]
    fn a_clip_moves_inside_the_blended_layer_and_paint_order_stays() {
        let pop = || DisplayItem::PopLayer;
        let list = vec![push(clip(1.0)), fill(1.0), push(multiply(0.5)), fill(2.0), pop(), fill(3.0), pop()];
        let want = vec![push(clip(1.0)), fill(1.0), pop(), push(multiply(0.5)), push(clip(1.0)), fill(2.0), pop(), pop(), push(clip(1.0)), fill(3.0), pop()];
        assert_eq!(sink_into_blends(list), want);
    }

    #[test]
    fn nested_clips_and_the_blended_layers_own_clip_stay_around_its_content() {
        let pop = || DisplayItem::PopLayer;
        let own = LayerParams { clip: clip(3.0).clip, ..multiply(1.0) };
        let list = vec![push(clip(1.0)), push(clip(2.0)), push(own), fill(4.0), pop(), pop(), pop()];
        let want = vec![push(multiply(1.0)), push(clip(1.0)), push(clip(2.0)), push(clip(3.0)), fill(4.0), pop(), pop(), pop(), pop()];
        assert_eq!(sink_into_blends(list), want);
    }

    #[test]
    fn a_group_or_a_mask_or_an_unclipped_blend_is_left_alone() {
        let pop = || DisplayItem::PopLayer;
        let isolated = LayerParams { isolate: true, ..clip(1.0) };
        let mask = LayerParams { blend: BlendMode::DestinationIn, ..clip(1.0) };
        let lists = [
            vec![push(clip(1.0)), push(isolated), push(multiply(1.0)), fill(1.0), pop(), pop(), pop()],
            vec![push(clip(1.0)), fill(1.0), push(mask), fill(2.0), pop(), pop()],
            vec![push(LayerParams { transform: crate::Affine::translate(2.0, 0.0), ..LayerParams::default() }), push(multiply(1.0)), fill(1.0), pop(), pop()],
        ];
        for list in lists {
            assert_eq!(sink_into_blends(list.clone()), list);
        }
    }
}
