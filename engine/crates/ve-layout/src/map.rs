//! Computed style to Taffy style.
#![deny(clippy::wildcard_enum_match_arm)]

use std::str::FromStr;

use taffy::style_helpers::{TaffyAuto, auto, length, percent};
use taffy::{AlignContent, AlignItems, BoxSizing, Dimension, Display, FlexDirection, FlexWrap, GridAutoFlow, GridPlacement, LengthPercentage, LengthPercentageAuto, Line, Overflow, Point, Position, Rect, Size, Style};
use ve_style::typed as css;
use ve_style::typed::ComputedStyle;

/// The role a box plays for its parent, which can blockify its `display`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inner {
    Block,
    Flex,
    Grid,
}

/// `(inner layout, outer is inline-level)` from the computed `display` keyword. `None`: no box.
pub fn display_of(cs: &ComputedStyle) -> Option<(Inner, bool)> {
    Some(match cs.display() {
        css::Display::None | css::Display::Contents => return None,
        css::Display::Block | css::Display::ListItem | css::Display::FlowRoot | css::Display::Table | css::Display::TableRow | css::Display::TableCell => (Inner::Block, false),
        css::Display::Flex => (Inner::Flex, false),
        css::Display::Grid => (Inner::Grid, false),
        css::Display::InlineBlock | css::Display::InlineTable => (Inner::Block, true),
        css::Display::InlineFlex => (Inner::Flex, true),
        css::Display::InlineGrid => (Inner::Grid, true),
        css::Display::Inline => (Inner::Block, true),
    })
}

/// The size a percentage resolves against: the containing block's content width, and its height when that is definite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis {
    pub width: f32,
    pub height: Option<f32>,
}

/// A length-percentage as Taffy takes it. A fixed part mixed with a percentage is a `calc()` that Taffy cannot resolve: it
/// becomes px once the containing block is known (`Builder::resolve_calc`), and the percentage alone until then.
fn lp(v: css::LengthPercentage, basis: Option<f32>) -> LengthPercentage {
    match (v.px != 0.0, v.percent != 0.0) {
        (_, false) => length(v.px),
        (false, true) => percent(v.percent / 100.0),
        (true, true) => match basis {
            Some(b) => length(v.resolve(b)),
            None => percent(v.percent / 100.0),
        },
    }
}

fn lpa(v: css::LengthPercentageAuto, basis: Option<f32>) -> LengthPercentageAuto {
    match v {
        css::LengthPercentageAuto::Auto => auto(),
        css::LengthPercentageAuto::Lp(l) => lp(l, basis).into(),
    }
}

fn dim(v: css::Size, basis: Option<f32>, what: &str) -> Dimension {
    match v {
        css::Size::Auto | css::Size::None => auto(),
        css::Size::Lp(l) => lp(l, basis).into(),
        css::Size::MinContent | css::Size::MaxContent | css::Size::FitContent => intrinsic(v, what),
    }
}

fn limit(v: css::Size, basis: Option<f32>, what: &str) -> LengthPercentageAuto {
    match v {
        css::Size::Auto | css::Size::None => auto(),
        css::Size::Lp(l) => lp(l, basis).into(),
        css::Size::MinContent | css::Size::MaxContent | css::Size::FitContent => intrinsic(v, what),
    }
}

/// `min-content` and `max-content` widths are measured by the builder (`fit_intrinsic_width`), and a `height` keyword is
/// the automatic block size, as in Chrome; the box gets `auto` here. Every other intrinsic keyword is refused.
fn intrinsic<T: TaffyAuto>(v: css::Size, what: &str) -> T {
    let measured = matches!(what, "width" | "min-width" | "max-width") && matches!(v, css::Size::MinContent | css::Size::MaxContent);
    if measured || what == "height" {
        return auto();
    }
    let keyword = match v {
        css::Size::MinContent => "min-content",
        css::Size::MaxContent => "max-content",
        css::Size::FitContent => "fit-content",
        css::Size::Auto | css::Size::None | css::Size::Lp(_) => "",
    };
    ve_dom::diag::unsupported(what, keyword, "Taffy has no intrinsic size keywords");
    auto()
}

/// The available space that measures `width`, `min-width` and `max-width` when they are `min-content` or `max-content`.
pub fn intrinsic_widths(cs: &ComputedStyle) -> [Option<taffy::AvailableSpace>; 3] {
    let space = |s: css::Size| match s {
        css::Size::MinContent => Some(taffy::AvailableSpace::MinContent),
        css::Size::MaxContent => Some(taffy::AvailableSpace::MaxContent),
        css::Size::Auto | css::Size::None | css::Size::Lp(_) | css::Size::FitContent => None,
    };
    [space(cs.width()), space(cs.min_width()), space(cs.max_width())]
}

/// True when a length of the box is `calc()` mixing `%` and a fixed part.
pub fn uses_pct_calc(cs: &ComputedStyle) -> bool {
    let mixed = |l: css::LengthPercentage| l.px != 0.0 && l.percent != 0.0;
    let mixed_auto = |l: css::LengthPercentageAuto| matches!(l, css::LengthPercentageAuto::Lp(l) if mixed(l));
    let mixed_size = |s: css::Size| matches!(s, css::Size::Lp(l) if mixed(l));
    [cs.top(), cs.right(), cs.bottom(), cs.left(), cs.margin_top(), cs.margin_right(), cs.margin_bottom(), cs.margin_left()].into_iter().any(mixed_auto)
        || [cs.width(), cs.height(), cs.min_width(), cs.min_height(), cs.max_width(), cs.max_height(), cs.flex_basis()].into_iter().any(mixed_size)
        || [cs.padding_top(), cs.padding_right(), cs.padding_bottom(), cs.padding_left(), cs.row_gap(), cs.column_gap()].into_iter().any(mixed)
}

pub fn uses_pct_size(cs: &ComputedStyle) -> bool {
    [cs.width(), cs.height(), cs.min_width(), cs.min_height(), cs.max_width(), cs.max_height()].into_iter().any(|s| matches!(s, css::Size::Lp(l) if l.percent != 0.0))
}

/// Writes the percentage sizes of `cs` into `style` as px: a box laid out alone has nothing for Taffy to take them of. A
/// percentage of an indefinite height is `auto`.
pub fn resolve_pct_size(style: &mut Style, cs: &ComputedStyle, cb: Basis) {
    let px = |v: css::Size, basis: Option<f32>| match v {
        css::Size::Lp(l) if l.percent != 0.0 => Some(basis.map(|b| l.resolve(b))),
        _ => None,
    };
    let dim = |v: Option<f32>| v.map_or_else(auto, length);
    let limit = |v: Option<f32>| v.map_or_else(auto, length);
    if let Some(v) = px(cs.width(), Some(cb.width)) {
        style.size.width = dim(v);
    }
    if let Some(v) = px(cs.height(), cb.height) {
        style.size.height = dim(v);
    }
    if let Some(v) = px(cs.min_width(), Some(cb.width)) {
        style.min_size.width = limit(v);
    }
    if let Some(v) = px(cs.min_height(), cb.height) {
        style.min_size.height = limit(v);
    }
    if let Some(v) = px(cs.max_width(), Some(cb.width)) {
        style.max_size.width = limit(v);
    }
    if let Some(v) = px(cs.max_height(), cb.height) {
        style.max_size.height = limit(v);
    }
}

fn align_items(a: css::Align, what: &str) -> AlignItems {
    match a {
        css::Align::Normal | css::Align::Auto => AlignItems::NORMAL,
        css::Align::Start => AlignItems::START,
        css::Align::End => AlignItems::END,
        css::Align::FlexStart => AlignItems::FLEX_START,
        css::Align::FlexEnd => AlignItems::FLEX_END,
        css::Align::Center => AlignItems::CENTER,
        css::Align::Stretch => AlignItems::STRETCH,
        css::Align::Baseline => AlignItems::BASELINE,
        css::Align::SelfStart => AlignItems::SELF_START,
        css::Align::SelfEnd => AlignItems::SELF_END,
        css::Align::SpaceBetween | css::Align::SpaceAround | css::Align::SpaceEvenly | css::Align::Left | css::Align::Right => {
            ve_dom::diag::unsupported(what, a.as_css(), "Taffy has no such item alignment");
            AlignItems::NORMAL
        }
    }
}

fn align_content(a: css::Align, what: &str) -> AlignContent {
    match a {
        css::Align::Normal | css::Align::Auto => AlignContent::NORMAL,
        css::Align::Start => AlignContent::START,
        css::Align::End => AlignContent::END,
        css::Align::FlexStart => AlignContent::FLEX_START,
        css::Align::FlexEnd => AlignContent::FLEX_END,
        css::Align::Center => AlignContent::CENTER,
        css::Align::Stretch => AlignContent::STRETCH,
        css::Align::SpaceBetween => AlignContent::SPACE_BETWEEN,
        css::Align::SpaceAround => AlignContent::SPACE_AROUND,
        css::Align::SpaceEvenly => AlignContent::SPACE_EVENLY,
        css::Align::Baseline | css::Align::SelfStart | css::Align::SelfEnd | css::Align::Left | css::Align::Right => {
            ve_dom::diag::unsupported(what, a.as_css(), "Taffy has no such content alignment");
            AlignContent::NORMAL
        }
    }
}

/// `align-self` and `justify-self`: `auto` defers to the container's `*-items`.
fn self_align(a: css::Align, what: &str) -> Option<AlignItems> {
    match a {
        css::Align::Auto => None,
        css::Align::Normal
        | css::Align::Start
        | css::Align::End
        | css::Align::FlexStart
        | css::Align::FlexEnd
        | css::Align::Center
        | css::Align::Stretch
        | css::Align::Baseline
        | css::Align::SpaceBetween
        | css::Align::SpaceAround
        | css::Align::SpaceEvenly
        | css::Align::SelfStart
        | css::Align::SelfEnd
        | css::Align::Left
        | css::Align::Right => Some(align_items(a, what)),
    }
}

fn overflow(o: css::Overflow) -> Overflow {
    match o {
        css::Overflow::Visible => Overflow::Visible,
        css::Overflow::Hidden => Overflow::Hidden,
        css::Overflow::Clip => Overflow::Clip,
        css::Overflow::Scroll | css::Overflow::Auto => Overflow::Scroll,
    }
}

fn grid_tracks(text: &str, what: &str) -> Vec<taffy::GridTemplateComponent<String>> {
    if text.is_empty() || text == "none" {
        return vec![];
    }
    type Tracks = taffy::GridTemplateTracks<String, taffy::GridTemplateComponent<String>>;
    Tracks::from_str(text).map(|t| t.tracks.into_iter().collect()).unwrap_or_else(|_| {
        ve_dom::diag::unsupported(what, text, "not understood");
        vec![]
    })
}

fn grid_auto(text: &str, what: &str) -> Vec<taffy::TrackSizingFunction> {
    if text.is_empty() {
        return vec![];
    }
    taffy::GridAutoTracks::from_str(text).map(|t| t.0).unwrap_or_else(|_| {
        ve_dom::diag::unsupported(what, text, "not understood");
        vec![]
    })
}

fn placement_part(text: &str, what: &str) -> GridPlacement<String> {
    if text.is_empty() {
        return GridPlacement::Auto;
    }
    GridPlacement::from_str(text).unwrap_or_else(|_| {
        ve_dom::diag::unsupported(what, text, "not understood");
        GridPlacement::Auto
    })
}

fn grid_auto_flow(f: css::GridAutoFlow) -> GridAutoFlow {
    match f {
        css::GridAutoFlow::Row => GridAutoFlow::Row,
        css::GridAutoFlow::Column => GridAutoFlow::Column,
        css::GridAutoFlow::RowDense => GridAutoFlow::RowDense,
        css::GridAutoFlow::ColumnDense => GridAutoFlow::ColumnDense,
    }
}

/// The Taffy style of an element box. `inner` is its layout mode after blockification.
pub fn taffy_style(cs: &ComputedStyle, inner: Inner, replaced: Option<Size<Option<f32>>>) -> Style {
    taffy_style_in(cs, inner, replaced, None)
}

/// As `taffy_style`, with `calc()` that mixes `%` and a fixed part resolved against the containing block `cb`.
pub fn taffy_style_in(cs: &ComputedStyle, inner: Inner, replaced: Option<Size<Option<f32>>>, cb: Option<Basis>) -> Style {
    let (bw, bh) = (cb.map(|c| c.width), cb.and_then(|c| c.height));
    let mut style = Style {
        display: match inner {
            Inner::Block => Display::Block,
            Inner::Flex => Display::Flex,
            Inner::Grid => Display::Grid,
        },
        box_sizing: match cs.box_sizing() {
            css::BoxSizing::BorderBox => BoxSizing::BorderBox,
            css::BoxSizing::ContentBox => BoxSizing::ContentBox,
        },
        overflow: Point { x: overflow(cs.overflow_x()), y: overflow(cs.overflow_y()) },
        position: match cs.position() {
            css::Position::Static => Position::Static,
            css::Position::Relative => Position::Relative,
            css::Position::Absolute => Position::Absolute,
            css::Position::Fixed => Position::Fixed,
            css::Position::Sticky => Position::Sticky,
        },
        inset: Rect { left: lpa(cs.left(), bw), right: lpa(cs.right(), bw), top: lpa(cs.top(), bh), bottom: lpa(cs.bottom(), bh) },
        size: Size { width: dim(cs.width(), bw, "width"), height: dim(cs.height(), bh, "height") },
        min_size: Size { width: limit(cs.min_width(), bw, "min-width"), height: limit(cs.min_height(), bh, "min-height") },
        max_size: Size { width: limit(cs.max_width(), bw, "max-width"), height: limit(cs.max_height(), bh, "max-height") },
        margin: Rect { left: lpa(cs.margin_left(), bw), right: lpa(cs.margin_right(), bw), top: lpa(cs.margin_top(), bw), bottom: lpa(cs.margin_bottom(), bw) },
        padding: Rect { left: lp(cs.padding_left(), bw), right: lp(cs.padding_right(), bw), top: lp(cs.padding_top(), bw), bottom: lp(cs.padding_bottom(), bw) },
        border: Rect { left: length(cs.border_left_width()), right: length(cs.border_right_width()), top: length(cs.border_top_width()), bottom: length(cs.border_bottom_width()) },
        align_items: align_items(cs.align_items(), "align-items"),
        align_self: self_align(cs.align_self(), "align-self"),
        justify_items: align_items(cs.justify_items(), "justify-items"),
        justify_self: self_align(cs.justify_self(), "justify-self"),
        align_content: align_content(cs.align_content(), "align-content"),
        justify_content: align_content(cs.justify_content(), "justify-content"),
        gap: Size { width: lp(cs.column_gap(), bw), height: lp(cs.row_gap(), bh) },
        flex_direction: match cs.flex_direction() {
            css::FlexDirection::Row => FlexDirection::Row,
            css::FlexDirection::RowReverse => FlexDirection::RowReverse,
            css::FlexDirection::Column => FlexDirection::Column,
            css::FlexDirection::ColumnReverse => FlexDirection::ColumnReverse,
        },
        flex_wrap: match cs.flex_wrap() {
            css::FlexWrap::NoWrap => FlexWrap::NoWrap,
            css::FlexWrap::Wrap => FlexWrap::Wrap,
            css::FlexWrap::WrapReverse => FlexWrap::WrapReverse,
        },
        flex_basis: dim(cs.flex_basis(), bw, "flex-basis"),
        flex_grow: cs.flex_grow(),
        flex_shrink: cs.flex_shrink(),
        aspect_ratio: cs.aspect_ratio().filter(|r| *r > 0.0),
        ..Style::default()
    };
    if inner == Inner::Grid {
        style.grid_template_columns = grid_tracks(cs.grid_template_columns(), "grid-template-columns");
        style.grid_template_rows = grid_tracks(cs.grid_template_rows(), "grid-template-rows");
        style.grid_auto_columns = grid_auto(cs.grid_auto_columns(), "grid-auto-columns");
        style.grid_auto_rows = grid_auto(cs.grid_auto_rows(), "grid-auto-rows");
        style.grid_auto_flow = grid_auto_flow(cs.grid_auto_flow());
    }
    style.grid_column = Line { start: placement_part(cs.grid_column_start(), "grid-column-start"), end: placement_part(cs.grid_column_end(), "grid-column-end") };
    style.grid_row = Line { start: placement_part(cs.grid_row_start(), "grid-row-start"), end: placement_part(cs.grid_row_end(), "grid-row-end") };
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
