//! Computed style to Taffy style.

use std::str::FromStr;

use taffy::style_helpers::{TaffyAuto, auto, length, percent};
use taffy::{
    AlignContent, AlignItems, BoxSizing, Dimension, Display, FlexDirection, FlexWrap, GridAutoFlow, GridPlacement, LengthPercentage, LengthPercentageAuto, Line, Overflow, Point, Position, Rect, Size, Style,
};
use ve_style::{ComputedStyle, Length, Property};

/// The role a box plays for its parent, which can blockify its `display`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inner {
    Block,
    Flex,
    Grid,
}

/// `(inner layout, outer is inline-level)` from the computed `display` keyword. `None`: no box.
pub fn display_of(cs: &ComputedStyle) -> Option<(Inner, bool)> {
    let d = cs.keyword(Property::Display).unwrap_or("inline");
    Some(match d {
        "none" | "contents" => return None,
        "block" | "list-item" | "flow-root" | "table" | "table-row" | "table-cell" => (Inner::Block, false),
        "flex" => (Inner::Flex, false),
        "grid" => (Inner::Grid, false),
        "inline-block" | "inline-table" => (Inner::Block, true),
        "inline-flex" => (Inner::Flex, true),
        "inline-grid" => (Inner::Grid, true),
        _ => (Inner::Block, true),
    })
}

/// The size a percentage resolves against: the containing block's content width, and its height when that is definite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis {
    pub width: f32,
    pub height: Option<f32>,
}

/// `calc()` with a percentage: Taffy cannot resolve it, so it waits for the containing block (`Builder::resolve_calc`).
fn calc_px(px: f32, pct: f32, basis: Option<f32>) -> Option<f32> {
    basis.map(|b| px + pct / 100.0 * b)
}

fn lp(l: Option<Length>, basis: Option<f32>) -> LengthPercentage {
    match l {
        Some(Length::Px(v)) => length(v),
        Some(Length::Percent(p)) => percent(p / 100.0),
        Some(Length::Calc { px, pct }) => match calc_px(px, pct, basis) {
            Some(v) => length(v),
            None if pct != 0.0 => percent(pct / 100.0),
            None => length(px),
        },
        _ => length(0.0),
    }
}

fn lpa(l: Option<Length>, basis: Option<f32>) -> LengthPercentageAuto {
    match l {
        Some(Length::Px(v)) => length(v),
        Some(Length::Percent(p)) => percent(p / 100.0),
        Some(Length::Calc { px, pct }) => match calc_px(px, pct, basis) {
            Some(v) => length(v),
            None if pct != 0.0 => percent(pct / 100.0),
            None => length(px),
        },
        _ => auto(),
    }
}

fn margin(l: Option<Length>, basis: Option<f32>) -> LengthPercentageAuto {
    match l {
        None => length(0.0),
        other => lpa(other, basis),
    }
}

fn dim(l: Option<Length>, basis: Option<f32>) -> Dimension {
    match l {
        Some(Length::Px(v)) => length(v),
        Some(Length::Percent(p)) => percent(p / 100.0),
        Some(Length::Calc { px, pct }) => match calc_px(px, pct, basis) {
            Some(v) => length(v),
            None if pct != 0.0 => percent(pct / 100.0),
            None => length(px),
        },
        _ => auto(),
    }
}

const LENGTH_PROPS: [Property; 25] = [
    Property::Width,
    Property::Height,
    Property::MinWidth,
    Property::MinHeight,
    Property::MaxWidth,
    Property::MaxHeight,
    Property::Left,
    Property::Right,
    Property::Top,
    Property::Bottom,
    Property::MarginLeft,
    Property::MarginRight,
    Property::MarginTop,
    Property::MarginBottom,
    Property::PaddingLeft,
    Property::PaddingRight,
    Property::PaddingTop,
    Property::PaddingBottom,
    Property::ColumnGap,
    Property::RowGap,
    Property::FlexBasis,
    Property::BorderLeftWidth,
    Property::BorderRightWidth,
    Property::BorderTopWidth,
    Property::BorderBottomWidth,
];

/// True when a length of the box is `calc()` mixing `%` and a fixed part.
pub fn uses_pct_calc(cs: &ComputedStyle) -> bool {
    LENGTH_PROPS.iter().any(|p| match cs.get(*p) {
        Some(ve_style::Value::Length(Length::Calc { pct, .. })) => *pct != 0.0,
        _ => false,
    })
}

fn align_items(k: Option<&str>, what: &str) -> AlignItems {
    match k {
        None => AlignItems::NORMAL,
        Some(k) => AlignItems::from_str(k).unwrap_or_else(|_| {
            ve_dom::diag::unsupported(what, k, "not understood");
            AlignItems::NORMAL
        }),
    }
}

fn align_content(k: Option<&str>, what: &str) -> AlignContent {
    match k {
        None => AlignContent::NORMAL,
        Some(k) => AlignContent::from_str(k).unwrap_or_else(|_| {
            ve_dom::diag::unsupported(what, k, "not understood");
            AlignContent::NORMAL
        }),
    }
}

fn overflow(k: Option<&str>) -> Overflow {
    match k {
        Some("hidden") => Overflow::Hidden,
        Some("clip") => Overflow::Clip,
        Some("scroll") | Some("auto") => Overflow::Scroll,
        _ => Overflow::Visible,
    }
}

fn flex_basis(cs: &ComputedStyle, basis: Option<f32>) -> Dimension {
    match cs.get(Property::FlexBasis) {
        Some(ve_style::Value::Length(l)) => dim(Some(*l), basis),
        _ => auto(),
    }
}

fn grid_tracks(text: Option<&str>, what: &str) -> Vec<taffy::GridTemplateComponent<String>> {
    let Some(t) = text else { return vec![] };
    type Tracks = taffy::GridTemplateTracks<String, taffy::GridTemplateComponent<String>>;
    Tracks::from_str(t).map(|t| t.tracks.into_iter().collect()).unwrap_or_else(|_| {
        ve_dom::diag::unsupported(what, t, "not understood");
        vec![]
    })
}

fn grid_auto(text: Option<&str>, what: &str) -> Vec<taffy::TrackSizingFunction> {
    let Some(t) = text else { return vec![] };
    taffy::GridAutoTracks::from_str(t).map(|t| t.0).unwrap_or_else(|_| {
        ve_dom::diag::unsupported(what, t, "not understood");
        vec![]
    })
}

fn placement_part(part: Option<&str>, what: &str, whole: &str) -> GridPlacement<String> {
    let Some(p) = part else { return GridPlacement::Auto };
    GridPlacement::from_str(p).unwrap_or_else(|_| {
        ve_dom::diag::unsupported(what, whole, "not understood");
        GridPlacement::Auto
    })
}

fn placement(text: Option<&str>, what: &str) -> Line<GridPlacement<String>> {
    let Some(t) = text else { return Line { start: GridPlacement::Auto, end: GridPlacement::Auto } };
    let mut parts = t.split('/').map(str::trim);
    let start = placement_part(parts.next(), what, t);
    let end = placement_part(parts.next(), what, t);
    Line { start, end }
}

/// The Taffy style of an element box. `inner` is its layout mode after blockification.
pub fn taffy_style(cs: &ComputedStyle, inner: Inner, replaced: Option<Size<Option<f32>>>) -> Style {
    taffy_style_in(cs, inner, replaced, None)
}

/// As `taffy_style`, with `calc()` that mixes `%` and a fixed part resolved against the containing block `cb`.
pub fn taffy_style_in(cs: &ComputedStyle, inner: Inner, replaced: Option<Size<Option<f32>>>, cb: Option<Basis>) -> Style {
    let g = |p| cs.length(p);
    let (bw, bh) = (cb.map(|c| c.width), cb.and_then(|c| c.height));
    let position = match cs.keyword(Property::Position) {
        Some("relative") => Position::Relative,
        Some("absolute") => Position::Absolute,
        Some("fixed") => Position::Fixed,
        Some("sticky") => Position::Sticky,
        _ => Position::Static,
    };
    let mut style = Style {
        display: match inner {
            Inner::Block => Display::Block,
            Inner::Flex => Display::Flex,
            Inner::Grid => Display::Grid,
        },
        box_sizing: if cs.keyword(Property::BoxSizing) == Some("border-box") { BoxSizing::BorderBox } else { BoxSizing::ContentBox },
        overflow: Point { x: overflow(cs.keyword(Property::OverflowX)), y: overflow(cs.keyword(Property::OverflowY)) },
        position,
        inset: Rect { left: lpa(g(Property::Left), bw), right: lpa(g(Property::Right), bw), top: lpa(g(Property::Top), bh), bottom: lpa(g(Property::Bottom), bh) },
        size: Size { width: dim(g(Property::Width), bw), height: dim(g(Property::Height), bh) },
        min_size: Size { width: lpa(g(Property::MinWidth), bw), height: lpa(g(Property::MinHeight), bh) },
        max_size: Size { width: lpa(g(Property::MaxWidth), bw), height: lpa(g(Property::MaxHeight), bh) },
        margin: Rect { left: margin(g(Property::MarginLeft), bw), right: margin(g(Property::MarginRight), bw), top: margin(g(Property::MarginTop), bw), bottom: margin(g(Property::MarginBottom), bw) },
        padding: Rect { left: lp(g(Property::PaddingLeft), bw), right: lp(g(Property::PaddingRight), bw), top: lp(g(Property::PaddingTop), bw), bottom: lp(g(Property::PaddingBottom), bw) },
        border: Rect { left: lp(g(Property::BorderLeftWidth), bw), right: lp(g(Property::BorderRightWidth), bw), top: lp(g(Property::BorderTopWidth), bw), bottom: lp(g(Property::BorderBottomWidth), bw) },
        align_items: align_items(cs.keyword(Property::AlignItems), "align-items"),
        align_self: cs.keyword(Property::AlignSelf).filter(|k| *k != "auto").map(|k| align_items(Some(k), "align-self")),
        justify_items: align_items(cs.keyword(Property::JustifyItems), "justify-items"),
        justify_self: cs.keyword(Property::JustifySelf).filter(|k| *k != "auto").map(|k| align_items(Some(k), "justify-self")),
        align_content: align_content(cs.keyword(Property::AlignContent), "align-content"),
        justify_content: align_content(cs.keyword(Property::JustifyContent), "justify-content"),
        gap: Size { width: lp(g(Property::ColumnGap), bw), height: lp(g(Property::RowGap), bh) },
        flex_direction: match cs.keyword(Property::FlexDirection) {
            Some("column") => FlexDirection::Column,
            Some("row-reverse") => FlexDirection::RowReverse,
            Some("column-reverse") => FlexDirection::ColumnReverse,
            _ => FlexDirection::Row,
        },
        flex_wrap: match cs.keyword(Property::FlexWrap) {
            Some("wrap") => FlexWrap::Wrap,
            Some("wrap-reverse") => FlexWrap::WrapReverse,
            _ => FlexWrap::NoWrap,
        },
        flex_basis: flex_basis(cs, bw),
        flex_grow: cs.number(Property::FlexGrow).unwrap_or(0.0),
        flex_shrink: cs.number(Property::FlexShrink).unwrap_or(1.0),
        aspect_ratio: cs.number(Property::AspectRatio).filter(|r| *r > 0.0),
        ..Style::default()
    };
    if inner == Inner::Grid {
        style.grid_template_columns = grid_tracks(cs.get(Property::GridTemplateColumns).and_then(raw_text), "grid-template-columns");
        style.grid_template_rows = grid_tracks(cs.get(Property::GridTemplateRows).and_then(raw_text), "grid-template-rows");
        style.grid_auto_columns = grid_auto(cs.get(Property::GridAutoColumns).and_then(raw_text), "grid-auto-columns");
        style.grid_auto_rows = grid_auto(cs.get(Property::GridAutoRows).and_then(raw_text), "grid-auto-rows");
        style.grid_auto_flow = match cs.keyword(Property::GridAutoFlow) {
            None => GridAutoFlow::default(),
            Some(k) => GridAutoFlow::from_str(k).unwrap_or_else(|_| {
                ve_dom::diag::unsupported("grid-auto-flow", k, "not understood");
                GridAutoFlow::default()
            }),
        };
    }
    style.grid_column = placement(cs.get(Property::GridColumn).and_then(raw_text), "grid-column");
    style.grid_row = placement(cs.get(Property::GridRow).and_then(raw_text), "grid-row");
    if let Some(r) = replaced {
        style.item_is_replaced = true;
        if let (Dimension::AUTO, Some(w)) = (style.size.width, r.width) {
            style.size.width = length(w);
        }
        if let (Dimension::AUTO, Some(h)) = (style.size.height, r.height) {
            style.size.height = length(h);
        }
    }
    style
}

fn raw_text(v: &ve_style::Value) -> Option<&str> {
    match v {
        ve_style::Value::Raw(t) => Some(t.as_str()),
        _ => None,
    }
}
