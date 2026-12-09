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

fn lp(l: Option<Length>) -> LengthPercentage {
    match l {
        Some(Length::Px(v)) => length(v),
        Some(Length::Percent(p)) => percent(p / 100.0),
        Some(Length::Calc { px, pct }) => {
            if pct != 0.0 {
                percent(pct / 100.0)
            } else {
                length(px)
            }
        }
        _ => length(0.0),
    }
}

fn lpa(l: Option<Length>) -> LengthPercentageAuto {
    match l {
        Some(Length::Px(v)) => length(v),
        Some(Length::Percent(p)) => percent(p / 100.0),
        Some(Length::Calc { px, pct }) => {
            if pct != 0.0 {
                percent(pct / 100.0)
            } else {
                length(px)
            }
        }
        _ => auto(),
    }
}

fn margin(l: Option<Length>) -> LengthPercentageAuto {
    match l {
        None => length(0.0),
        other => lpa(other),
    }
}

fn dim(l: Option<Length>) -> Dimension {
    match l {
        Some(Length::Px(v)) => length(v),
        Some(Length::Percent(p)) => percent(p / 100.0),
        Some(Length::Calc { px, pct }) => {
            if pct != 0.0 {
                percent(pct / 100.0)
            } else {
                length(px)
            }
        }
        _ => auto(),
    }
}

fn align_items(k: Option<&str>) -> AlignItems {
    k.and_then(|k| AlignItems::from_str(k).ok()).unwrap_or(AlignItems::NORMAL)
}

fn align_content(k: Option<&str>) -> AlignContent {
    k.and_then(|k| AlignContent::from_str(k).ok()).unwrap_or(AlignContent::NORMAL)
}

fn overflow(k: Option<&str>) -> Overflow {
    match k {
        Some("hidden") => Overflow::Hidden,
        Some("clip") => Overflow::Clip,
        Some("scroll") | Some("auto") => Overflow::Scroll,
        _ => Overflow::Visible,
    }
}

fn flex_basis(cs: &ComputedStyle) -> Dimension {
    match cs.get(Property::FlexBasis) {
        Some(ve_style::Value::Length(l)) => dim(Some(*l)),
        _ => auto(),
    }
}

fn grid_tracks(text: Option<&str>) -> Vec<taffy::GridTemplateComponent<String>> {
    let Some(t) = text else { return vec![] };
    type Tracks = taffy::GridTemplateTracks<String, taffy::GridTemplateComponent<String>>;
    Tracks::from_str(t).map(|t| t.tracks.into_iter().collect()).unwrap_or_default()
}

fn grid_auto(text: Option<&str>) -> Vec<taffy::TrackSizingFunction> {
    let Some(t) = text else { return vec![] };
    taffy::GridAutoTracks::from_str(t).map(|t| t.0).unwrap_or_default()
}

fn placement(text: Option<&str>) -> Line<GridPlacement<String>> {
    let auto_line = Line { start: GridPlacement::Auto, end: GridPlacement::Auto };
    let Some(t) = text else { return auto_line };
    let mut parts = t.split('/').map(str::trim);
    let start = parts.next().and_then(|p| GridPlacement::from_str(p).ok()).unwrap_or(GridPlacement::Auto);
    let end = parts.next().and_then(|p| GridPlacement::from_str(p).ok()).unwrap_or(GridPlacement::Auto);
    Line { start, end }
}

/// The Taffy style of an element box. `inner` is its layout mode after blockification.
pub fn taffy_style(cs: &ComputedStyle, inner: Inner, replaced: Option<Size<Option<f32>>>) -> Style {
    let g = |p| cs.length(p);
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
        inset: Rect { left: lpa(g(Property::Left)), right: lpa(g(Property::Right)), top: lpa(g(Property::Top)), bottom: lpa(g(Property::Bottom)) },
        size: Size { width: dim(g(Property::Width)), height: dim(g(Property::Height)) },
        min_size: Size { width: lpa(g(Property::MinWidth)), height: lpa(g(Property::MinHeight)) },
        max_size: Size { width: lpa(g(Property::MaxWidth)), height: lpa(g(Property::MaxHeight)) },
        margin: Rect { left: margin(g(Property::MarginLeft)), right: margin(g(Property::MarginRight)), top: margin(g(Property::MarginTop)), bottom: margin(g(Property::MarginBottom)) },
        padding: Rect { left: lp(g(Property::PaddingLeft)), right: lp(g(Property::PaddingRight)), top: lp(g(Property::PaddingTop)), bottom: lp(g(Property::PaddingBottom)) },
        border: Rect { left: lp(g(Property::BorderLeftWidth)), right: lp(g(Property::BorderRightWidth)), top: lp(g(Property::BorderTopWidth)), bottom: lp(g(Property::BorderBottomWidth)) },
        align_items: align_items(cs.keyword(Property::AlignItems)),
        align_self: cs.keyword(Property::AlignSelf).filter(|k| *k != "auto").map(|k| align_items(Some(k))),
        justify_items: align_items(cs.keyword(Property::JustifyItems)),
        justify_self: cs.keyword(Property::JustifySelf).filter(|k| *k != "auto").map(|k| align_items(Some(k))),
        align_content: align_content(cs.keyword(Property::AlignContent)),
        justify_content: align_content(cs.keyword(Property::JustifyContent)),
        gap: Size { width: lp(g(Property::ColumnGap)), height: lp(g(Property::RowGap)) },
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
        flex_basis: flex_basis(cs),
        flex_grow: cs.number(Property::FlexGrow).unwrap_or(0.0),
        flex_shrink: cs.number(Property::FlexShrink).unwrap_or(1.0),
        aspect_ratio: cs.number(Property::AspectRatio).filter(|r| *r > 0.0),
        ..Style::default()
    };
    if inner == Inner::Grid {
        style.grid_template_columns = grid_tracks(cs.get(Property::GridTemplateColumns).and_then(raw_text));
        style.grid_template_rows = grid_tracks(cs.get(Property::GridTemplateRows).and_then(raw_text));
        style.grid_auto_columns = grid_auto(cs.get(Property::GridAutoColumns).and_then(raw_text));
        style.grid_auto_rows = grid_auto(cs.get(Property::GridAutoRows).and_then(raw_text));
        style.grid_auto_flow = cs.keyword(Property::GridAutoFlow).and_then(|k| GridAutoFlow::from_str(k).ok()).unwrap_or_default();
    }
    style.grid_column = placement(cs.get(Property::GridColumn).and_then(raw_text));
    style.grid_row = placement(cs.get(Property::GridRow).and_then(raw_text));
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
