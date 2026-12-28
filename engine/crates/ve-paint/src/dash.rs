//! `stroke-dasharray` and `stroke-dashoffset` of an svg element as the attributes usvg reads. usvg ignores `pathLength`, so
//! when it is set the dash lengths are scaled by `actual length / pathLength`, as the spec says.

use kurbo::{BezPath, Circle, Ellipse, Line, Shape};
use ve_dom::{Document, NodeId};
use ve_style::typed::ComputedStyle;

const ACCURACY: f64 = 0.01;

fn number(doc: &Document, node: NodeId, name: &str) -> Option<f64> {
    doc.get_attribute(node, name).and_then(|v| v.trim().parse::<f64>().ok())
}

fn points(doc: &Document, node: NodeId) -> Option<Vec<kurbo::Point>> {
    let raw = doc.get_attribute(node, "points")?;
    let nums: Vec<f64> = raw.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).map(str::parse).collect::<Result<_, _>>().ok()?;
    Some(nums.as_chunks::<2>().0.iter().map(|p| kurbo::Point::new(p[0], p[1])).collect())
}

/// The length of the element's geometry in user units. `None`: the element is not a shape or an attribute is not a plain number.
fn geometry_length(doc: &Document, node: NodeId) -> Option<f64> {
    let tag = doc.tag(node)?;
    let n = |name: &str| number(doc, node, name);
    let poly = |close: bool| {
        let pts = points(doc, node)?;
        let mut path = BezPath::new();
        for (i, p) in pts.iter().enumerate() {
            if i == 0 { path.move_to(*p) } else { path.line_to(*p) }
        }
        if close {
            path.close_path();
        }
        Some(path.perimeter(ACCURACY))
    };
    match tag {
        "path" => BezPath::from_svg(doc.get_attribute(node, "d")?).ok().map(|p| p.perimeter(ACCURACY)),
        "line" => Some(Line::new((n("x1").unwrap_or(0.0), n("y1").unwrap_or(0.0)), (n("x2").unwrap_or(0.0), n("y2").unwrap_or(0.0))).perimeter(ACCURACY)),
        "polyline" => poly(false),
        "polygon" => poly(true),
        "circle" => Some(Circle::new((0.0, 0.0), n("r")?).perimeter(ACCURACY)),
        "ellipse" => Some(Ellipse::new((0.0, 0.0), (n("rx")?, n("ry")?), 0.0).perimeter(ACCURACY)),
        "rect" => {
            let (w, h) = (n("width")?, n("height")?);
            let rect = kurbo::Rect::new(0.0, 0.0, w, h);
            let (rx, ry) = (n("rx"), n("ry"));
            let radius = match (rx, ry) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => 0.0,
            };
            Some(rect.to_rounded_rect(radius.min(w / 2.0).min(h / 2.0).max(0.0)).perimeter(ACCURACY))
        }
        _ => None,
    }
}

fn num(v: f64) -> String {
    ((v * 1e4).round() / 1e4).to_string()
}

fn text(values: &[f64]) -> String {
    if values.is_empty() {
        return "none".into();
    }
    values.iter().map(|v| num(*v)).collect::<Vec<_>>().join(",")
}

/// The `stroke-dasharray` and `stroke-dashoffset` attributes for one element.
pub(crate) fn attrs(doc: &Document, node: NodeId, s: &ComputedStyle) -> [(&'static str, String); 2] {
    let (mut array, mut offset): (Vec<f64>, f64) = (s.stroke_dasharray().iter().map(|v| f64::from(*v)).collect(), f64::from(s.stroke_dashoffset()));
    if let Some(declared) = doc.get_attribute(node, "pathLength").and_then(|v| v.trim().parse::<f64>().ok()) {
        let has_dash = !array.is_empty() || offset != 0.0;
        match geometry_length(doc, node) {
            Some(actual) if declared > 0.0 => {
                let k = actual / declared;
                array.iter_mut().for_each(|v| *v *= k);
                offset *= k;
            }
            Some(_) => {}
            None if has_dash => {
                ve_dom::diag::unsupported("pathLength", &declared.to_string(), "the length of this element cannot be measured, so dashes cannot follow it")
            }
            None => {}
        }
    }
    [("stroke-dasharray", text(&array)), ("stroke-dashoffset", num(offset))]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg(shape: &str, css: &str) -> (Document, NodeId, ve_style::typed::StyleMap) {
        let doc = Document::parse(&format!("<style>{css}</style><body><svg>{shape}</svg>"));
        let node = doc.get_element_by_id("t").unwrap();
        let styles = ve_style::typed::StyleEngine::new(ve_style::collect_style_sources(&doc, std::path::Path::new("."))).resolve(&doc);
        (doc, node, styles)
    }

    #[test]
    fn path_length_scales_dashes_by_the_real_length() {
        let (doc, node, styles) = svg(r#"<path id=t pathLength=1 d="M0 0 L100 0"/>"#, "#t{stroke-dasharray:.5 .25;stroke-dashoffset:.2}");
        let [(_, array), (_, offset)] = attrs(&doc, node, styles.get(node).unwrap());
        assert_eq!((array.as_str(), offset.as_str()), ("50,25", "20"));
    }

    #[test]
    fn no_path_length_keeps_user_units_and_none_stays_none() {
        let (doc, node, styles) = svg(r#"<circle id=t r=10 />"#, "#t{stroke-dasharray:6 3}");
        assert_eq!(attrs(&doc, node, styles.get(node).unwrap())[0].1, "6,3");
        let (doc, node, styles) = svg(r#"<circle id=t r=10 />"#, "");
        assert_eq!(attrs(&doc, node, styles.get(node).unwrap()), [("stroke-dasharray", "none".to_string()), ("stroke-dashoffset", "0".to_string())]);
    }

    #[test]
    fn shape_lengths() {
        let (doc, node, _) = svg(r#"<rect id=t width=30 height=20 />"#, "");
        assert!((geometry_length(&doc, node).unwrap() - 100.0).abs() < 1e-6);
        let (doc, node, _) = svg(r#"<polygon id=t points="0,0 10,0 10,10 0,10" />"#, "");
        assert!((geometry_length(&doc, node).unwrap() - 40.0).abs() < 1e-6);
        let (doc, node, _) = svg(r#"<circle id=t r=10 />"#, "");
        assert!((geometry_length(&doc, node).unwrap() - 62.8318).abs() < 1e-2);
    }
}
