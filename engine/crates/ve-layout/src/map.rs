//! Computed style to Taffy style.
#![deny(clippy::wildcard_enum_match_arm)]

use std::str::FromStr;

use taffy::style_helpers::{TaffyAuto, auto, length, percent};
use taffy::{
    AlignContent, AlignItems, BoxSizing, Dimension, Display, FlexDirection, FlexWrap, GridAutoFlow, GridPlacement, LengthPercentage, LengthPercentageAuto,
    Line, Overflow, Point, Position, Rect, Size, Style,
};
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
        css::Display::Block | css::Display::ListItem | css::Display::FlowRoot | css::Display::Table | css::Display::TableRow | css::Display::TableCell => {
            (Inner::Block, false)
        }
        css::Display::Flex => (Inner::Flex, false),
        css::Display::Grid => (Inner::Grid, false),
        css::Display::InlineBlock | css::Display::InlineTable => (Inner::Block, true),
        css::Display::InlineFlex => (Inner::Flex, true),
        css::Display::InlineGrid => (Inner::Grid, true),
        css::Display::Inline => (Inner::Block, true),
    })
}

/// The content width of a box as wide as its containing block: what its margin, border and padding leave, and the insets of an
/// absolutely positioned one.
pub fn filled_width(cs: &ComputedStyle) -> css::LengthPercentage {
    let edges = cs.border_left_width() + cs.border_right_width();
    let inside = [cs.padding_left(), cs.padding_right()];
    let mut outside = vec![cs.margin_left(), cs.margin_right()];
    if matches!(cs.position(), css::Position::Absolute | css::Position::Fixed) {
        outside.extend([cs.left(), cs.right()]);
    }
    let limited =
        [cs.min_width(), cs.max_width(), cs.min_height(), cs.max_height()].iter().any(|s| matches!(s, css::Size::Lp(l) if *l != css::LengthPercentage::ZERO));
    if limited && cs.box_sizing() == css::BoxSizing::BorderBox && (edges != 0.0 || inside.iter().any(|l| *l != css::LengthPercentage::ZERO)) {
        ve_dom::diag::unsupported("box-sizing", "border-box", "a min or max size on an <svg> with only a viewBox, a border or padding");
    }
    let lengths = outside.into_iter().filter_map(|m| if let css::LengthPercentageAuto::Lp(l) = m { Some(l) } else { None }).chain(inside);
    let mut width = css::LengthPercentage { px: -edges, percent: 100.0 };
    for l in lengths {
        width.px -= l.px;
        width.percent -= l.percent;
    }
    width
}

/// A length-percentage where a negative value is 0.
pub fn lp(v: css::LengthPercentage) -> LengthPercentage {
    signed(v, false)
}

fn signed(v: css::LengthPercentage, allow_negative: bool) -> LengthPercentage {
    match (v.px != 0.0, v.percent != 0.0) {
        (_, false) => length(v.px),
        (false, true) => percent(v.percent / 100.0),
        (true, true) => LengthPercentage::calc(taffy::px_plus_percent(v.px, v.percent, allow_negative)),
    }
}

/// A margin or an inset, which may be negative.
fn lpa(v: css::LengthPercentageAuto) -> LengthPercentageAuto {
    match v {
        css::LengthPercentageAuto::Auto => auto(),
        css::LengthPercentageAuto::Lp(l) => signed(l, true).into(),
    }
}

fn dim(v: css::Size, what: &str) -> Dimension {
    match v {
        css::Size::Auto | css::Size::None => auto(),
        css::Size::Lp(l) => lp(l).into(),
        css::Size::FitContent if what == "width" => Dimension::fit_content(),
        css::Size::MinContent | css::Size::MaxContent | css::Size::FitContent => intrinsic(v, what),
    }
}

fn limit(v: css::Size, what: &str) -> LengthPercentageAuto {
    match v {
        css::Size::Auto | css::Size::None => auto(),
        css::Size::Lp(l) => lp(l).into(),
        css::Size::MinContent | css::Size::MaxContent | css::Size::FitContent => intrinsic(v, what),
    }
}

/// `min-content` and `max-content` widths are measured by the builder (`fit_intrinsic_width`), and a `height` keyword is
/// the automatic block size, as in Chrome; the box gets `auto` here. Every other keyword but `width: fit-content` is refused.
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
    ve_dom::diag::unsupported(what, keyword, "this intrinsic size is not supported here");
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

pub fn uses_pct_size(cs: &ComputedStyle) -> bool {
    [cs.width(), cs.height(), cs.min_width(), cs.min_height(), cs.max_width(), cs.max_height()]
        .into_iter()
        .any(|s| matches!(s, css::Size::Lp(l) if l.percent != 0.0))
}

/// True when a size, a margin or a padding of the box has a percentage.
pub fn uses_pct(cs: &ComputedStyle) -> bool {
    uses_pct_size(cs)
        || [cs.margin_top(), cs.margin_right(), cs.margin_bottom(), cs.margin_left()]
            .into_iter()
            .any(|m| matches!(m, css::LengthPercentageAuto::Lp(l) if l.percent != 0.0))
        || [cs.padding_top(), cs.padding_right(), cs.padding_bottom(), cs.padding_left()].into_iter().any(|l| l.percent != 0.0)
}

/// What a percentage resolves against: the width of the containing block, and its height when that is definite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis {
    pub width: f32,
    pub height: Option<f32>,
}

/// Writes the percentages of `cs` into `style` as px: a box laid out alone has nothing for Taffy to take them of. A
/// percentage of an indefinite height is `auto`.
pub fn resolve_pct(style: &mut Style, cs: &ComputedStyle, cb: Basis) {
    let (width, height) = (Some(cb.width), cb.height);
    let size = |v: css::Size, basis: Option<f32>| match v {
        css::Size::Lp(l) if l.percent != 0.0 => Some(basis.map(|b| l.resolve(b).max(0.0))),
        css::Size::Auto | css::Size::None | css::Size::Lp(_) | css::Size::MinContent | css::Size::MaxContent | css::Size::FitContent => None,
    };
    let sizes = [(&mut style.size.width, cs.width(), width), (&mut style.size.height, cs.height(), height)];
    for (to, v, basis) in sizes {
        if let Some(v) = size(v, basis) {
            *to = v.map_or_else(auto, length);
        }
    }
    let limits = [
        (&mut style.min_size.width, cs.min_width(), width),
        (&mut style.min_size.height, cs.min_height(), height),
        (&mut style.max_size.width, cs.max_width(), width),
        (&mut style.max_size.height, cs.max_height(), height),
    ];
    for (to, v, basis) in limits {
        if let Some(v) = size(v, basis) {
            *to = v.map_or_else(auto, length);
        }
    }
    let margins = [
        (&mut style.margin.left, cs.margin_left()),
        (&mut style.margin.right, cs.margin_right()),
        (&mut style.margin.top, cs.margin_top()),
        (&mut style.margin.bottom, cs.margin_bottom()),
    ];
    for (to, v) in margins {
        if let css::LengthPercentageAuto::Lp(l) = v {
            *to = length(l.resolve(cb.width));
        }
    }
    let paddings = [
        (&mut style.padding.left, cs.padding_left()),
        (&mut style.padding.right, cs.padding_right()),
        (&mut style.padding.top, cs.padding_top()),
        (&mut style.padding.bottom, cs.padding_bottom()),
    ];
    for (to, l) in paddings {
        *to = length(l.resolve(cb.width).max(0.0));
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

/// Size containment sizes a box as if it were empty. That changes nothing when no size comes from the content.
fn contain_size(cs: &ComputedStyle) {
    let auto = |s: css::Size| !matches!(s, css::Size::Lp(_));
    let set = |a: css::LengthPercentageAuto, b: css::LengthPercentageAuto| a != css::LengthPercentageAuto::Auto && b != css::LengthPercentageAuto::Auto;
    let absolute = matches!(cs.position(), css::Position::Absolute | css::Position::Fixed);
    let width_from_content = auto(cs.width()) && !(absolute && set(cs.left(), cs.right()));
    let height_from_content = auto(cs.height()) && !(absolute && set(cs.top(), cs.bottom()));
    let c = cs.contain();
    if (c.size && (width_from_content || height_from_content)) || (c.inline_size && width_from_content) {
        ve_dom::diag::unsupported("contain", "size", "size containment of a box whose size comes from its content");
    }
}

/// The Taffy style of an element box. `inner` is its layout mode after blockification.
pub fn taffy_style(cs: &ComputedStyle, inner: Inner, replaced: Option<Size<Option<f32>>>) -> Style {
    let contexts = cs.contexts();
    contain_size(cs);
    let mut style = Style {
        holds: taffy::ContainingBlockClaims { absolute: contexts.holds_absolute, fixed: contexts.holds_fixed },
        contain: match (cs.contain().layout, cs.contain().paint) {
            (true, true) => taffy::Contain::CONTENT,
            (true, false) => taffy::Contain::LAYOUT,
            (false, true) => taffy::Contain::PAINT,
            (false, false) => taffy::Contain::NONE,
        },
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
        inset: Rect { left: lpa(cs.left()), right: lpa(cs.right()), top: lpa(cs.top()), bottom: lpa(cs.bottom()) },
        size: Size { width: dim(cs.width(), "width"), height: dim(cs.height(), "height") },
        min_size: Size { width: limit(cs.min_width(), "min-width"), height: limit(cs.min_height(), "min-height") },
        max_size: Size { width: limit(cs.max_width(), "max-width"), height: limit(cs.max_height(), "max-height") },
        margin: Rect { left: lpa(cs.margin_left()), right: lpa(cs.margin_right()), top: lpa(cs.margin_top()), bottom: lpa(cs.margin_bottom()) },
        padding: Rect { left: lp(cs.padding_left()), right: lp(cs.padding_right()), top: lp(cs.padding_top()), bottom: lp(cs.padding_bottom()) },
        border: Rect {
            left: length(cs.border_left_width()),
            right: length(cs.border_right_width()),
            top: length(cs.border_top_width()),
            bottom: length(cs.border_bottom_width()),
        },
        align_items: align_items(cs.align_items(), "align-items"),
        align_self: self_align(cs.align_self(), "align-self"),
        justify_items: align_items(cs.justify_items(), "justify-items"),
        justify_self: self_align(cs.justify_self(), "justify-self"),
        align_content: align_content(cs.align_content(), "align-content"),
        justify_content: align_content(cs.justify_content(), "justify-content"),
        gap: Size { width: lp(cs.column_gap()), height: lp(cs.row_gap()) },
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
        flex_basis: dim(cs.flex_basis(), "flex-basis"),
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
    style.grid_column =
        Line { start: placement_part(cs.grid_column_start(), "grid-column-start"), end: placement_part(cs.grid_column_end(), "grid-column-end") };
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
