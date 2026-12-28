//! `mask-image` and its longhands as display items. The masked content is drawn in an isolated group; the mask is a second group
//! drawn over it with the destination-in operator, so each pixel of the content keeps the alpha of the mask. Inside the mask group
//! each layer is drawn with the Porter-Duff operator of its `mask-composite`, from the bottom layer up.

use super::{Builder, MAX_TILES, pixelated, repeats_on, round_tile};
use crate::convert::{self, record};
use crate::image as geo;
use crate::{BlendMode, Brush, Clip, CornerRadii, DisplayItem, GradientStop, Image, LayerParams, Rect};
use ve_style::Rgba;
use ve_style::typed::{BackgroundRepeat, BackgroundSize, ComputedStyle, MaskBox, MaskComposite, MaskMode, Offset2, css};

pub(super) struct MaskPlan {
    /// The painting area of the mask: content outside it is hidden.
    pub clip: Rect,
    /// The mask group, from its `PushLayer` to its `PopLayer`.
    pub items: Vec<DisplayItem>,
}

fn composite_blend(c: MaskComposite) -> BlendMode {
    match c {
        MaskComposite::Add => BlendMode::Normal,
        MaskComposite::Subtract => BlendMode::SourceOut,
        MaskComposite::Intersect => BlendMode::SourceIn,
        MaskComposite::Exclude => BlendMode::Xor,
    }
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
    let (x1, y1) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

fn contains(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x && inner.y >= outer.y && inner.x + inner.w <= outer.x + outer.w && inner.y + inner.h <= outer.y + outer.h
}

/// The mask of a colour is its luminance times its alpha, as an alpha-only colour. A gradient interpolates premultiplied colours,
/// so a gradient of these stops is the luminance of the gradient.
fn luminance_stops(stops: &[GradientStop]) -> Vec<GradientStop> {
    stops
        .iter()
        .map(|s| {
            let y = 0.2126 * s.color.r as f32 + 0.7152 * s.color.g as f32 + 0.0722 * s.color.b as f32;
            GradientStop { offset: s.offset, color: Rgba::new(0, 0, 0, (y / 255.0 * s.color.a as f32).round().clamp(0.0, 255.0) as u8) }
        })
        .collect()
}

fn luminance_brush(b: Brush) -> Brush {
    match b {
        Brush::Solid(c) => Brush::Solid(luminance_stops(&[GradientStop { offset: 0.0, color: c }])[0].color),
        Brush::Linear { start, end, stops, repeat } => Brush::Linear { start, end, stops: luminance_stops(&stops), repeat },
        Brush::Radial { center, radius, ratio, stops, repeat } => Brush::Radial { center, radius, ratio, stops: luminance_stops(&stops), repeat },
        Brush::Conic { center, from, stops } => Brush::Conic { center, from, stops: luminance_stops(&stops) },
    }
}

impl Builder<'_> {
    fn mask_box(&self, id: ve_layout::BoxId, rect: Rect, b: MaskBox) -> Option<Rect> {
        match b {
            MaskBox::BorderBox | MaskBox::StrokeBox | MaskBox::ViewBox => Some(rect),
            MaskBox::MarginBox => {
                record("mask-clip", "margin-box", "margin-box is painted as border-box");
                Some(rect)
            }
            MaskBox::PaddingBox => Some(self.padding_box(id, rect)),
            MaskBox::ContentBox | MaskBox::FillBox => {
                let p = self.padding_box(id, rect);
                let pd = self.layout.get(id).padding;
                Some(Rect { x: p.x + pd.left, y: p.y + pd.top, w: (p.w - pd.left - pd.right).max(0.0), h: (p.h - pd.top - pd.bottom).max(0.0) })
            }
            MaskBox::NoClip => None,
        }
    }

    pub(super) fn mask_plan(&mut self, id: ve_layout::BoxId, s: &ComputedStyle) -> Option<MaskPlan> {
        let images = s.mask_image();
        if images.iter().all(|i| matches!(i, css::Image::None)) {
            return None;
        }
        let rect = self.rect_of(id);
        let n = images.len();
        let (positions, sizes, repeats, modes, composites, clips, origins) =
            (s.mask_position(), s.mask_size(), s.mask_repeat(), s.mask_mode(), s.mask_composite(), s.mask_clip(), s.mask_origin());
        let boxes: Vec<(Option<Rect>, Rect)> = (0..n)
            .map(|i| {
                let origin = match origins[i % origins.len()] {
                    MaskBox::NoClip => MaskBox::BorderBox,
                    b => b,
                };
                (self.mask_box(id, rect, clips[i % clips.len()]), self.mask_box(id, rect, origin).unwrap_or(rect))
            })
            .collect();
        let mut area: Option<Rect> = None;
        let mut unbounded = false;
        for (clip, _) in &boxes {
            match clip {
                Some(c) => area = Some(area.map_or(*c, |a| union(a, *c))),
                None => unbounded = true,
            }
        }
        let clip = match (area, unbounded) {
            (Some(a), false) => a,
            _ => self.ink_bounds(id),
        };
        let group = |blend| {
            DisplayItem::PushLayer(LayerParams {
                blend,
                clip: Some(Clip::Rect { rect: clip, radii: CornerRadii::default() }),
                isolate: true,
                ..LayerParams::default()
            })
        };
        let mut items = vec![group(BlendMode::DestinationIn)];
        let (current, ctx) = (s.color(), s.length_ctx());
        for i in (0..n).rev() {
            let blend = if i + 1 == n { BlendMode::Normal } else { composite_blend(composites[i % composites.len()]) };
            let (layer_clip, origin) = boxes[i];
            let layer = self.mask_layer(
                id,
                &images[i],
                modes[i % modes.len()],
                origin,
                layer_clip.unwrap_or(clip),
                sizes[i % sizes.len()],
                positions[i % positions.len()],
                repeats[i % repeats.len()],
                current,
                ctx,
            );
            items.push(group(blend));
            items.extend(layer);
            items.push(DisplayItem::PopLayer);
        }
        items.push(DisplayItem::PopLayer);
        Some(MaskPlan { clip, items })
    }

    #[allow(clippy::too_many_arguments)]
    fn mask_layer(
        &mut self,
        id: ve_layout::BoxId,
        image: &css::Image<'static>,
        mode: MaskMode,
        area: Rect,
        clip: Rect,
        spec: BackgroundSize,
        pos: Offset2,
        repeat: BackgroundRepeat,
        current: Rgba,
        ctx: ve_style::LengthCtx,
    ) -> Vec<DisplayItem> {
        let luminance = mode == MaskMode::Luminance;
        let (g, url) = match image {
            css::Image::None => return vec![],
            css::Image::Gradient(g) => (Some(g), None),
            css::Image::Url(u) => (None, Some(u.url.to_string())),
            css::Image::ImageSet(_) => {
                record("mask-image", "image-set()", "image-set() is not supported");
                return vec![];
            }
        };
        let loaded = match &url {
            Some(u) => {
                if let Some(mask_id) = u.strip_prefix('#') {
                    return self.html_svg_mask(id, mask_id, mode);
                }
                match self.files.load(u) {
                    Some(img) => Some(img),
                    None => {
                        record("mask-image", u, "the image cannot be loaded");
                        return vec![];
                    }
                }
            }
            None => None,
        };
        let intrinsic = loaded.as_ref().map(|i| i.size());
        let tile = round_tile(geo::tile_size(spec, intrinsic, (area.w, area.h)), &area, repeat);
        if tile.0 <= 0.0 || tile.1 <= 0.0 {
            return vec![];
        }
        let (ox, oy) = geo::tile_origin(area, tile, pos);
        let (rx, ry) = (repeats_on(repeat.x), repeats_on(repeat.y));
        if let Some(Image::Raster(r)) = &loaded {
            let pixelated = self.style(id).is_some_and(pixelated);
            let fitted = if pixelated { r.clone() } else { self.files.mip(r, tile.0 * self.device_scale, tile.1 * self.device_scale) };
            let image = if luminance { self.files.luminance(&fitted) } else { fitted };
            return vec![DisplayItem::Picture {
                clip,
                radii: CornerRadii::default(),
                image,
                dest: Rect { x: ox, y: oy, w: tile.0, h: tile.1 },
                repeat_x: rx,
                repeat_y: ry,
                pixelated,
            }];
        }
        let xs = geo::axis_starts(ox, tile.0, clip.x, clip.x + clip.w, rx);
        let ys = geo::axis_starts(oy, tile.1, clip.y, clip.y + clip.h, ry);
        if xs.len() * ys.len() > MAX_TILES {
            record("mask-image", "", "the mask has too many tiles");
            return vec![];
        }
        let mut tiles = Vec::new();
        for &y in &ys {
            for &x in &xs {
                tiles.push(Rect { x, y, w: tile.0, h: tile.1 });
            }
        }
        let mut items = Vec::new();
        match (g, &loaded) {
            (Some(g), _) => {
                for t in &tiles {
                    match convert::gradient(g, *t, current, ctx) {
                        Ok(b) => {
                            items.push(DisplayItem::FillRect { rect: *t, radii: CornerRadii::default(), brush: if luminance { luminance_brush(b) } else { b } })
                        }
                        Err(reason) => record("mask-image", &convert::css_text(image), &reason),
                    }
                }
            }
            (None, Some(Image::Svg(svg))) => {
                if luminance {
                    record("mask-mode", "luminance", "luminance of an svg mask image is not supported");
                    return vec![];
                }
                let markup = ve_image::svg_at_size(svg, tile.0, tile.1);
                if crate::svgfilter::masks_something(&markup) {
                    record("mask-image", "", "an svg mask image with a masked element is not supported");
                    return vec![];
                }
                let node = self.layout.get(id).node;
                for t in &tiles {
                    items.push(DisplayItem::Svg { node, rect: *t, markup: markup.clone() });
                }
            }
            _ => return vec![],
        }
        if tiles.iter().all(|t| contains(clip, *t)) {
            return items;
        }
        let mut wrapped =
            vec![DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect: clip, radii: CornerRadii::default() }), ..LayerParams::default() })];
        wrapped.extend(items);
        wrapped.push(DisplayItem::PopLayer);
        wrapped
    }
}
