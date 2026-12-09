//! CPU compositor on vello_cpu, for machines without a GPU. Same display list, same pixels as the GPU path for
//! fills, strokes, gradients, shadows, layers, transforms, clips, blend modes and text. Css filters and inline svg
//! are not drawn here.

use crate::{CompError, Compositor};
use std::collections::HashMap;
use std::sync::Arc;
use ve_encode::{Frame, PixelFormat};
use ve_paint::{BlendMode, Brush, Clip, CornerRadii, DisplayItem, DisplayList, LayerParams};
use ve_style::Rgba;
use vello_cpu::kurbo::{Affine as KAffine, BezPath, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke};
use vello_cpu::peniko::{BlendMode as PBlend, Blob, Color, Compose, Fill, FontData, Gradient, Mix};
use vello_cpu::{Glyph, Pixmap, RenderContext, Resources};

pub struct CpuCompositor {
    ctx: RenderContext,
    pixmap: Pixmap,
    resources: Resources,
    size: (u16, u16),
    fonts: HashMap<u64, FontData>,
    layers: Vec<bool>,
}

struct Bytes(Arc<Vec<u8>>);

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

fn color(c: Rgba) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, c.a)
}

fn rect(r: ve_paint::Rect) -> Rect {
    Rect::new(r.x as f64, r.y as f64, (r.x + r.w) as f64, (r.y + r.h) as f64)
}

fn rrect(r: Rect, c: CornerRadii) -> RoundedRect {
    RoundedRect::from_rect(r, RoundedRectRadii::new(c.top_left as f64, c.top_right as f64, c.bottom_right as f64, c.bottom_left as f64))
}

fn blend(b: BlendMode) -> PBlend {
    let mix = match b {
        BlendMode::Normal | BlendMode::PlusLighter => Mix::Normal,
        BlendMode::Multiply => Mix::Multiply,
        BlendMode::Screen => Mix::Screen,
        BlendMode::Overlay => Mix::Overlay,
        BlendMode::Darken => Mix::Darken,
        BlendMode::Lighten => Mix::Lighten,
        BlendMode::ColorDodge => Mix::ColorDodge,
        BlendMode::ColorBurn => Mix::ColorBurn,
        BlendMode::HardLight => Mix::HardLight,
        BlendMode::SoftLight => Mix::SoftLight,
        BlendMode::Difference => Mix::Difference,
        BlendMode::Exclusion => Mix::Exclusion,
    };
    PBlend::new(mix, if b == BlendMode::PlusLighter { Compose::PlusLighter } else { Compose::SrcOver })
}

impl CpuCompositor {
    pub fn new() -> Self {
        CpuCompositor { ctx: RenderContext::new(1, 1), pixmap: Pixmap::new(1, 1), resources: Resources::new(), size: (1, 1), fonts: HashMap::new(), layers: Vec::new() }
    }

    pub fn insert_font(&mut self, blob_id: u64, data: Arc<Vec<u8>>, index: u32) {
        self.fonts.insert(blob_id, FontData::new(Blob::new(Arc::new(Bytes(data))), index));
    }

    pub fn render_into(&mut self, list: &DisplayList, out: &mut Frame) -> Result<(), CompError> {
        let (w, h) = (list.width as u16, list.height as u16);
        if self.size != (w, h) {
            self.ctx = RenderContext::new(w, h);
            self.pixmap = Pixmap::new(w, h);
            self.size = (w, h);
        }
        self.ctx.reset();
        self.layers.clear();
        self.ctx.set_transform(KAffine::IDENTITY);
        self.ctx.set_paint(color(list.background));
        self.ctx.fill_rect(&Rect::new(0.0, 0.0, w as f64, h as f64));
        let mut stack: Vec<KAffine> = vec![KAffine::IDENTITY];
        for item in &list.items {
            self.item(item, &mut stack);
        }
        self.ctx.flush();
        self.ctx.render(&mut self.pixmap, &mut self.resources);
        out.width = list.width;
        out.height = list.height;
        out.format = PixelFormat::Rgba8;
        out.data.resize(list.width as usize * list.height as usize * 4, 0);
        for (dst, p) in out.data.chunks_exact_mut(4).zip(self.pixmap.data()) {
            let a = p.a as u32;
            let un = |c: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a / 2) / a).min(255) as u8 };
            dst.copy_from_slice(&[un(p.r), un(p.g), un(p.b), p.a]);
        }
        Ok(())
    }

    fn set_brush(&mut self, brush: &Brush) {
        match brush {
            Brush::Solid(c) => self.ctx.set_paint(color(*c)),
            Brush::Linear { start, end, stops } => {
                let s: Vec<(f32, Color)> = stops.iter().map(|g| (g.offset, color(g.color))).collect();
                let g = Gradient::new_linear((start.0 as f64, start.1 as f64), (end.0 as f64, end.1 as f64)).with_stops(s.as_slice());
                self.ctx.set_paint(g);
            }
            Brush::Radial { center, radius, stops, .. } => {
                let s: Vec<(f32, Color)> = stops.iter().map(|g| (g.offset, color(g.color))).collect();
                let g = Gradient::new_radial((center.0 as f64, center.1 as f64), *radius).with_stops(s.as_slice());
                self.ctx.set_paint(g);
            }
        }
    }

    fn path_of(clip: &Clip) -> BezPath {
        match clip {
            Clip::Rect { rect: r, radii } => rrect(rect(*r), *radii).to_path(0.1),
            Clip::Path(d) => BezPath::from_svg(d).unwrap_or_default(),
        }
    }

    fn item(&mut self, item: &DisplayItem, stack: &mut Vec<KAffine>) {
        let tf = *stack.last().unwrap_or(&KAffine::IDENTITY);
        self.ctx.set_transform(tf);
        match item {
            DisplayItem::FillRect { rect: r, radii, brush } => {
                self.set_brush(brush);
                self.ctx.fill_path(&rrect(rect(*r), *radii).to_path(0.1));
            }
            DisplayItem::StrokeRect { rect: r, radii, width, brush } => {
                self.set_brush(brush);
                let half = (*width / 2.0) as f64;
                let shrink = |v: f32| (v as f64 - half).max(0.0) as f32;
                let rr = CornerRadii { top_left: shrink(radii.top_left), top_right: shrink(radii.top_right), bottom_right: shrink(radii.bottom_right), bottom_left: shrink(radii.bottom_left) };
                self.ctx.set_stroke(Stroke::new(*width as f64));
                self.ctx.stroke_path(&rrect(rect(*r).inflate(-half, -half), rr).to_path(0.1));
            }
            DisplayItem::BoxShadow { rect: r, radii, dx, dy, blur, spread, color: c, inset } => {
                let boxr = rect(*r);
                let sigma = (*blur / 2.0).max(0.0);
                let max_r = radii.top_left.max(radii.top_right).max(radii.bottom_right).max(radii.bottom_left);
                self.ctx.set_paint(color(*c));
                if *inset {
                    return;
                }
                let sh = boxr.inflate(*spread as f64, *spread as f64) + vello_cpu::kurbo::Vec2::new(*dx as f64, *dy as f64);
                let reach = 3.0 * sigma as f64 + 1.0;
                let mut mask = sh.inflate(reach, reach).union(boxr).inflate(1.0, 1.0).to_path(0.1);
                mask.extend(rrect(boxr, *radii).path_elements(0.1));
                self.ctx.set_fill_rule(Fill::EvenOdd);
                self.ctx.push_clip_layer(&mask);
                self.ctx.set_fill_rule(Fill::NonZero);
                if sigma < 0.01 {
                    self.ctx.fill_path(&RoundedRect::from_rect(sh, (max_r + spread).max(0.0) as f64).to_path(0.1));
                } else {
                    self.ctx.fill_blurred_rounded_rect(&sh, (max_r + spread).max(0.0), sigma);
                }
                self.ctx.pop_layer();
            }
            DisplayItem::Text { run, brush, .. } => {
                let Some(font) = self.fonts.get(&run.font.blob_id).cloned() else { return };
                self.set_brush(brush);
                let glyphs: Vec<Glyph> = run.glyphs.iter().map(|g| Glyph { id: g.id, x: g.x, y: g.y }).collect();
                let _ = self.ctx.glyph_run(&mut self.resources, &font).font_size(run.font_size).hint(false).fill_glyphs(glyphs.into_iter());
            }
            DisplayItem::Svg { .. } => {}
            DisplayItem::PushLayer(p) => self.push(p, stack),
            DisplayItem::PopLayer => {
                if stack.len() > 1 {
                    stack.pop();
                    if self.layers.pop().unwrap_or(false) {
                        self.ctx.pop_layer();
                    }
                }
            }
        }
    }
}

impl CpuCompositor {
    fn push(&mut self, p: &LayerParams, stack: &mut Vec<KAffine>) {
        let tf = *stack.last().unwrap_or(&KAffine::IDENTITY) * KAffine::new(p.transform.0);
        stack.push(tf);
        let grouped = p.opacity < 1.0 || p.blend != BlendMode::Normal || p.isolate;
        if p.clip.is_none() && !grouped {
            self.layers.push(false);
            return;
        }
        self.ctx.set_transform(tf);
        let clip = p.clip.as_ref().map(Self::path_of);
        let b = (p.blend != BlendMode::Normal).then(|| blend(p.blend));
        let o = (p.opacity < 1.0).then_some(p.opacity);
        self.ctx.push_layer(clip.as_ref(), b, o, None, None);
        self.layers.push(true);
    }
}

impl Default for CpuCompositor {
    fn default() -> Self {
        Self::new()
    }
}

impl Compositor for CpuCompositor {
    fn render(&mut self, list: &DisplayList) -> Result<Frame, CompError> {
        let mut out = Frame { width: 0, height: 0, format: PixelFormat::Rgba8, data: Vec::new() };
        self.render_into(list, &mut out)?;
        Ok(out)
    }
}
