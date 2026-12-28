//! An svg `<filter>` resolved for one layer. usvg reads the element (units, subregions, defaults, `color-interpolation-filters`);
//! this module checks that every primitive is one the compositors run and keeps the result with the map from the filter's user
//! space to the layer's.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use usvg::filter::{Input, Kind};

/// What Blink reads from the markup of one primitive where usvg resolves it another way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    /// The subregion as Blink sets it: a missing `x`, `y`, `width` or `height` comes from the union of the inputs' subregions
    /// (the filter region for feTile and for a primitive with no input), where usvg takes the filter region.
    pub subregion: usvg::NonZeroRect,
    /// feMorphology axes whose radius is zero or missing: Blink leaves that axis as it is, usvg makes the radius 1.
    pub flat: (bool, bool),
}

#[derive(Clone)]
pub struct SvgFilter {
    pub filter: Arc<usvg::filter::Filter>,
    /// One per primitive of `filter`.
    pub facts: Arc<[Facts]>,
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
        let name = match p.kind() {
            Kind::Blend(_)
            | Kind::ColorMatrix(_)
            | Kind::ComponentTransfer(_)
            | Kind::Composite(_)
            | Kind::ConvolveMatrix(_)
            | Kind::DisplacementMap(_)
            | Kind::DropShadow(_)
            | Kind::Flood(_)
            | Kind::GaussianBlur(_)
            | Kind::Merge(_)
            | Kind::Morphology(_)
            | Kind::Offset(_)
            | Kind::Tile(_)
            | Kind::Turbulence(_)
            | Kind::DiffuseLighting(_)
            | Kind::SpecularLighting(_) => continue,
            Kind::Image(_) => "feImage",
        };
        return Err(format!("{name} is not supported"));
    }
    Ok(())
}

type Parsed = Result<(Arc<usvg::filter::Filter>, Arc<[Facts]>, [f64; 6], f32), String>;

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

/// usvg 0.48 clamps `feColorMatrix type="saturate"` to `[0, 1]`, while CSS/SVG Filter Effects allows values above 1.
/// Rewrite `saturate` values above 1 into their equivalent `type="matrix"` before usvg parses the markup.
fn expand_saturate_above_one(markup: &str) -> std::borrow::Cow<'_, str> {
    if !markup.contains("saturate") {
        return std::borrow::Cow::Borrowed(markup);
    }
    let mut out = String::with_capacity(markup.len() + 64);
    let mut rest = markup;
    let mut changed = false;
    while let Some(pos) = rest.find("<feColorMatrix") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        let Some(end) = after.find('>') else {
            out.push_str(after);
            rest = "";
            break;
        };
        let tag = &after[..=end];
        if let Some(rewritten) = rewrite_saturate_tag(tag) {
            out.push_str(&rewritten);
            changed = true;
        } else {
            out.push_str(tag);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    if changed { std::borrow::Cow::Owned(out) } else { std::borrow::Cow::Borrowed(markup) }
}

fn attr_span<'a>(tag: &'a str, name: &str) -> Option<(usize, usize, &'a str)> {
    let mut i = 0;
    let bytes = tag.as_bytes();
    while i < bytes.len() {
        let rest = &tag[i..];
        if let Some(pos) = rest.find(name) {
            let start = i + pos;
            let before_ok = start > 0 && bytes[start - 1].is_ascii_whitespace();
            let after = start + name.len();
            if before_ok && after < bytes.len() && bytes[after] == b'=' {
                let q = after + 1;
                if q < bytes.len() && (bytes[q] == b'"' || bytes[q] == b'\'') {
                    let quote = bytes[q] as char;
                    if let Some(close) = tag[q + 1..].find(quote) {
                        let val_start = q + 1;
                        let val_end = val_start + close;
                        return Some((val_start, val_end, &tag[val_start..val_end]));
                    }
                }
            }
            i = start + 1;
        } else {
            break;
        }
    }
    None
}

fn rewrite_saturate_tag(tag: &str) -> Option<String> {
    let (ts, te, tv) = attr_span(tag, "type")?;
    if tv.trim() != "saturate" {
        return None;
    }
    let (vs, ve, vv) = attr_span(tag, "values")?;
    let s: f32 = vv.trim().parse().ok()?;
    if s <= 1.0 {
        return None;
    }
    let m = format!(
        "{} {} {} 0 0 {} {} {} 0 0 {} {} {} 0 0 0 0 0 1 0",
        0.213 + 0.787 * s,
        0.715 - 0.715 * s,
        0.072 - 0.072 * s,
        0.213 - 0.213 * s,
        0.715 + 0.285 * s,
        0.072 - 0.072 * s,
        0.213 - 0.213 * s,
        0.715 - 0.715 * s,
        0.072 + 0.928 * s,
    );
    let mut out = String::with_capacity(tag.len() + m.len());
    if ts < vs {
        out.push_str(&tag[..ts]);
        out.push_str("matrix");
        out.push_str(&tag[te..vs]);
        out.push_str(&m);
        out.push_str(&tag[ve..]);
    } else {
        out.push_str(&tag[..vs]);
        out.push_str(&m);
        out.push_str(&tag[ve..ts]);
        out.push_str("matrix");
        out.push_str(&tag[te..]);
    }
    Some(out)
}

fn parse_uncached(markup: &str) -> Parsed {
    let markup = expand_saturate_above_one(markup);
    let tree = usvg::Tree::from_str(&markup, &usvg::Options::default()).map_err(|e| format!("the filter markup does not parse: {e}"))?;
    let g = find(tree.root()).ok_or_else(|| "the filter reference matches no filter element".to_string())?;
    let f = g.filters().first().ok_or_else(|| "no filter".to_string())?.clone();
    check(&f)?;
    let facts = facts(&markup, &f)?;
    let t = g.abs_transform();
    Ok((f, facts.into(), [t.sx as f64, t.ky as f64, t.kx as f64, t.sy as f64, t.tx as f64, t.ty as f64], g.opacity().get()))
}

/// The inputs a primitive reads.
pub fn inputs(k: &Kind) -> Vec<&Input> {
    match k {
        Kind::Blend(b) => vec![b.input1(), b.input2()],
        Kind::ColorMatrix(m) => vec![m.input()],
        Kind::ComponentTransfer(t) => vec![t.input()],
        Kind::Composite(c) => vec![c.input1(), c.input2()],
        Kind::ConvolveMatrix(m) => vec![m.input()],
        Kind::DiffuseLighting(l) => vec![l.input()],
        Kind::DisplacementMap(d) => vec![d.input1(), d.input2()],
        Kind::DropShadow(d) => vec![d.input()],
        Kind::GaussianBlur(b) => vec![b.input()],
        Kind::Merge(m) => m.inputs().iter().collect(),
        Kind::Morphology(m) => vec![m.input()],
        Kind::Offset(o) => vec![o.input()],
        Kind::SpecularLighting(l) => vec![l.input()],
        Kind::Tile(t) => vec![t.input()],
        Kind::Flood(_) | Kind::Image(_) | Kind::Turbulence(_) => vec![],
    }
}

fn union(a: usvg::NonZeroRect, b: usvg::NonZeroRect) -> usvg::NonZeroRect {
    usvg::NonZeroRect::from_ltrb(a.left().min(b.left()), a.top().min(b.top()), a.right().max(b.right()), a.bottom().max(b.bottom())).unwrap_or(a)
}

const PRIMITIVES: [&str; 17] = [
    "feBlend",
    "feColorMatrix",
    "feComponentTransfer",
    "feComposite",
    "feConvolveMatrix",
    "feDiffuseLighting",
    "feDisplacementMap",
    "feDropShadow",
    "feFlood",
    "feGaussianBlur",
    "feImage",
    "feMerge",
    "feMorphology",
    "feOffset",
    "feSpecularLighting",
    "feTile",
    "feTurbulence",
];

/// The facts of each primitive of `f`, read from the `<filter>` element of `markup` that usvg made it from.
fn facts(markup: &str, f: &usvg::filter::Filter) -> Result<Vec<Facts>, String> {
    let doc = usvg::roxmltree::Document::parse(markup).map_err(|e| format!("the filter markup does not parse: {e}"))?;
    let el = doc.descendants().find(|n| n.has_tag_name("filter") && n.attribute("id") == Some(f.id())).ok_or("the filter element is not in the markup")?;
    let raw: Vec<_> = el.children().filter(|n| n.is_element() && PRIMITIVES.contains(&n.tag_name().name())).collect();
    if raw.len() != f.primitives().len() {
        return Err("the primitives of this filter cannot be matched to its markup (a filter that inherits primitives by href is not supported)".into());
    }
    let region = f.rect();
    let mut out: Vec<Facts> = Vec::with_capacity(raw.len());
    for (i, (p, n)) in f.primitives().iter().zip(&raw).enumerate() {
        let subregion_of = |input: &Input| match input {
            Input::SourceGraphic | Input::SourceAlpha => region,
            Input::Reference(name) => f.primitives()[..i].iter().rposition(|q| q.result() == name).map_or(region, |j| out[j].subregion),
        };
        let ins = inputs(p.kind());
        let default =
            if ins.is_empty() || matches!(p.kind(), Kind::Tile(_)) { region } else { ins.iter().map(|i| subregion_of(i)).reduce(union).unwrap_or(region) };
        let r = p.rect();
        let pick = |name: &str, given: f32, fallback: f32| if n.has_attribute(name) { given } else { fallback };
        let (x, y) = (pick("x", r.x(), default.x()), pick("y", r.y(), default.y()));
        let (w, h) = (pick("width", r.width(), default.width()), pick("height", r.height(), default.height()));
        let subregion = usvg::NonZeroRect::from_xywh(x, y, w, h).ok_or("a filter primitive has an empty subregion")?;
        let mut flat = (false, false);
        if matches!(p.kind(), Kind::Morphology(_)) {
            let radii: Vec<f32> = n
                .attribute("radius")
                .unwrap_or("0")
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|t| !t.is_empty())
                .filter_map(|t| t.parse().ok())
                .collect();
            let (rx, ry) = match radii[..] {
                [r] => (r, r),
                [rx, ry] => (rx, ry),
                _ => (0.0, 0.0),
            };
            if rx < 0.0 || ry < 0.0 {
                return Err("feMorphology with a negative radius is not supported".into());
            }
            flat = (rx == 0.0, ry == 0.0);
        }
        out.push(Facts { subregion, flat });
    }
    Ok(out)
}

/// A filter built from `markup` whose map to the layer is `origin` (page pixels) after the svg's own map.
pub fn resolve(markup: &str, origin: (f32, f32)) -> Result<(SvgFilter, f32), String> {
    let (key, parsed) = parse(markup);
    let (filter, facts, m, opacity) = parsed?;
    let to_layer = [m[0], m[1], m[2], m[3], m[4] + origin.0 as f64, m[5] + origin.1 as f64];
    Ok((SvgFilter { filter, facts, to_layer, key }, opacity))
}

/// An svg picture (`<img>` or a background) whose markup filters one element, as vello_svg draws no filters: the markup with the
/// `filter` attribute taken off, to be drawn under the filter. `None` when nothing in the picture is filtered.
pub fn picture(markup: &str) -> Result<Option<String>, String> {
    if !markup.contains("filter") {
        return Ok(None);
    }
    let tree = usvg::Tree::from_str(markup, &usvg::Options::default()).map_err(|e| format!("the svg picture does not parse: {e}"))?;
    match count_filtered(tree.root()) {
        0 => return Ok(None),
        1 => {}
        _ => return Err("an svg picture with more than one filtered element is not supported".into()),
    }
    let plain = strip_filter_attributes(markup);
    let left = usvg::Tree::from_str(&plain, &usvg::Options::default()).map(|t| count_filtered(t.root())).unwrap_or(1);
    if left > 0 {
        return Err("a filter set by a style in an svg picture is not supported: use the filter attribute".into());
    }
    Ok(Some(plain))
}

/// Whether an svg picture masks an element: vello_svg draws no masks.
pub fn masks_something(markup: &str) -> bool {
    fn any(g: &usvg::Group) -> bool {
        g.mask().is_some() || g.children().iter().any(|n| matches!(n, usvg::Node::Group(inner) if any(inner)))
    }
    markup.contains("mask") && usvg::Tree::from_str(markup, &usvg::Options::default()).is_ok_and(|t| any(t.root()))
}

fn count_filtered(g: &usvg::Group) -> usize {
    usize::from(!g.filters().is_empty()) + g.children().iter().map(|n| if let usvg::Node::Group(inner) = n { count_filtered(inner) } else { 0 }).sum::<usize>()
}

fn strip_filter_attributes(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut rest = markup;
    while let Some((start, end, _)) = attr_span(rest, "filter") {
        let name_at = rest[..start].rfind("filter").unwrap_or(start);
        out.push_str(&rest[..name_at]);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAIN: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='256' height='256'><filter id='n'><feTurbulence baseFrequency='0.9'/></filter><rect width='256' height='256' filter='url(#n)'/></svg>";

    #[test]
    fn a_filtered_svg_picture_gives_its_markup_without_the_filter_or_a_reason() {
        let plain = picture(GRAIN).unwrap().unwrap();
        assert!(!plain.contains("url(#n)") && plain.contains("<filter id='n'>"), "{plain}");
        assert_eq!(picture("<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><rect width='4' height='4'/></svg>").unwrap(), None);
        assert!(picture(&GRAIN.replace("</svg>", "<circle r='4' filter='url(#n)'/></svg>")).unwrap_err().contains("more than one"));
        assert!(picture(&GRAIN.replace("filter='url(#n)'", "style='filter:url(#n)'")).unwrap_err().contains("style"));
    }
}
