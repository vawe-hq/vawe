//! An svg `<filter>` resolved for one layer. usvg reads the element (units, subregions, defaults, `color-interpolation-filters`);
//! this module checks that every primitive is one the compositors run and keeps the result with the map from the filter's user
//! space to the layer's.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use usvg::filter::Kind;

#[derive(Clone)]
pub struct SvgFilter {
    pub filter: Arc<usvg::filter::Filter>,
    /// Filter user space to the layer's coordinates (page pixels), row-major `[a b c d e f]` as `Affine`.
    pub to_layer: [f64; 6],
    /// Names the markup and the map: two filters with one key are the same filter.
    pub key: u64,
}

impl PartialEq for SvgFilter {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.to_layer == other.to_layer
    }
}

impl std::fmt::Debug for SvgFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SvgFilter({}, key {:x})", self.filter.id(), self.key)
    }
}

/// The primitives the compositors run. Anything else is refused when the display list is built.
pub fn check(filter: &usvg::filter::Filter) -> Result<(), String> {
    for p in filter.primitives() {
        match p.kind() {
            Kind::GaussianBlur(b) if b.std_dev_x().get() != b.std_dev_y().get() => return Err("feGaussianBlur with different x and y deviations is not supported".into()),
            Kind::Blend(b) if matches!(b.mode(), usvg::BlendMode::Hue | usvg::BlendMode::Saturation | usvg::BlendMode::Color | usvg::BlendMode::Luminosity) => return Err("feBlend with a non-separable mode is not supported".into()),
            _ => {}
        }
        let name = match p.kind() {
            Kind::Blend(_) | Kind::ColorMatrix(_) | Kind::ComponentTransfer(_) | Kind::Composite(_) | Kind::DisplacementMap(_) | Kind::Flood(_) | Kind::GaussianBlur(_) | Kind::Merge(_) | Kind::Offset(_) | Kind::Turbulence(_) => continue,
            Kind::ConvolveMatrix(_) => "feConvolveMatrix",
            Kind::DiffuseLighting(_) => "feDiffuseLighting",
            Kind::DropShadow(_) => "feDropShadow",
            Kind::Image(_) => "feImage",
            Kind::Morphology(_) => "feMorphology",
            Kind::SpecularLighting(_) => "feSpecularLighting",
            Kind::Tile(_) => "feTile",
        };
        return Err(format!("{name} is not supported"));
    }
    Ok(())
}

type Parsed = Result<(Arc<usvg::filter::Filter>, [f64; 6], f32), String>;

thread_local! {
    static PARSED: RefCell<HashMap<u64, Parsed>> = RefCell::new(HashMap::new());
}

fn hash_of(markup: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    markup.hash(&mut h);
    h.finish()
}

/// What usvg made of the first filtered element of `markup`: the filter, the element's map to the svg's pixels and its opacity.
pub fn parse(markup: &str) -> (u64, Parsed) {
    let key = hash_of(markup);
    let hit = PARSED.with(|c| c.borrow().get(&key).cloned());
    if let Some(hit) = hit {
        return (key, hit);
    }
    let made = parse_uncached(markup);
    PARSED.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 256 {
            c.clear();
        }
        c.insert(key, made.clone());
    });
    (key, made)
}

fn find(g: &usvg::Group) -> Option<&usvg::Group> {
    if !g.filters().is_empty() {
        return Some(g);
    }
    g.children().iter().find_map(|n| match n {
        usvg::Node::Group(inner) => find(inner),
        _ => None,
    })
}

fn parse_uncached(markup: &str) -> Parsed {
    let tree = usvg::Tree::from_str(markup, &usvg::Options::default()).map_err(|e| format!("the filter markup does not parse: {e}"))?;
    let g = find(tree.root()).ok_or_else(|| "the filter reference matches no filter element".to_string())?;
    let f = g.filters().first().ok_or_else(|| "no filter".to_string())?.clone();
    check(&f)?;
    let t = g.abs_transform();
    Ok((f, [t.sx as f64, t.ky as f64, t.kx as f64, t.sy as f64, t.tx as f64, t.ty as f64], g.opacity().get()))
}

/// A filter built from `markup` whose map to the layer is `origin` (page pixels) after the svg's own map.
pub fn resolve(markup: &str, origin: (f32, f32)) -> Result<(SvgFilter, f32), String> {
    let (key, parsed) = parse(markup);
    let (filter, m, opacity) = parsed?;
    let to_layer = [m[0], m[1], m[2], m[3], m[4] + origin.0 as f64, m[5] + origin.1 as f64];
    Ok((SvgFilter { filter, to_layer, key }, opacity))
}
