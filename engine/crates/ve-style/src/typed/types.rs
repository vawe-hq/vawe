//! Value types of the typed computed style. Every type is an enum or a struct: no strings, no either/or lengths.

use crate::Rgba;
use lightningcss::properties::masking::ClipPath as CssClipPath;

/// The computed `clip-path`. lightningcss has no `path()`, so that shape is kept apart.
#[derive(Clone, Debug, PartialEq)]
pub enum ClipPath {
    Css(CssClipPath<'static>),
    /// SVG path data in pixels from the corner of the border box, filled nonzero.
    Path(String),
}

/// `px + percent% of the basis`. `calc(50% - 4px)` keeps both parts. `percent` is in percent points (50 means 50%).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LengthPercentage {
    pub px: f32,
    pub percent: f32,
}

impl LengthPercentage {
    pub const ZERO: LengthPercentage = LengthPercentage { px: 0.0, percent: 0.0 };

    pub const fn px(px: f32) -> Self {
        LengthPercentage { px, percent: 0.0 }
    }

    /// `0%` is not `0px`: of a size that is not known it is `auto`. It is held as the smallest percentage there is.
    pub const fn percent(percent: f32) -> Self {
        LengthPercentage { px: 0.0, percent: if percent == 0.0 { f32::MIN_POSITIVE } else { percent } }
    }

    /// The one place a length-percentage meets its containing-block size.
    pub fn resolve(self, basis: f32) -> f32 {
        self.px + self.percent / 100.0 * basis
    }

    pub fn is_px_only(self) -> bool {
        self.percent == 0.0
    }

    pub(crate) fn add(self, o: Self, sign: f32) -> Self {
        LengthPercentage { px: self.px + sign * o.px, percent: self.percent + sign * o.percent }
    }

    pub(crate) fn scale(self, k: f32) -> Self {
        LengthPercentage { px: self.px * k, percent: self.percent * k }
    }
}

/// The `contain` property. `strict` and `content` are kept as what they stand for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Containment {
    pub size: bool,
    pub inline_size: bool,
    pub layout: bool,
    pub style: bool,
    pub paint: bool,
}

/// What a block is for the boxes inside it: a stacking context, and the containing block of absolute and fixed boxes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contexts {
    pub stacks: bool,
    pub holds_absolute: bool,
    pub holds_fixed: bool,
}

/// `<length-percentage> | auto` (margins, insets, flex-basis).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LengthPercentageAuto {
    Auto,
    Lp(LengthPercentage),
}

impl LengthPercentageAuto {
    pub const ZERO: LengthPercentageAuto = LengthPercentageAuto::Lp(LengthPercentage::ZERO);
}

/// `width`, `height`, `min-*`, `max-*`. `None` occurs only for `max-*`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Auto,
    None,
    Lp(LengthPercentage),
    MinContent,
    MaxContent,
    FitContent,
}

/// The two radii of one corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerRadius {
    pub x: LengthPercentage,
    pub y: LengthPercentage,
}

/// One side of `background-size`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SizeSide {
    Auto,
    Lp(LengthPercentage),
}

/// One layer of `background-size`. A percentage is of the positioning area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BackgroundSize {
    Cover,
    Contain,
    Explicit(SizeSide, SizeSide),
}

/// One axis of `background-repeat` (`space` is Unsupported).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatAxis {
    Repeat,
    NoRepeat,
    Round,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackgroundRepeat {
    pub x: RepeatAxis,
    pub y: RepeatAxis,
}

/// `object-position`: each offset resolves against the free space (container minus content), so `right 10px` is
/// `{ px: -10, percent: 100 }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offset2 {
    pub x: LengthPercentage,
    pub y: LengthPercentage,
}

/// A colour that may still be `currentcolor`. Resolve with `ComputedStyle::resolve_color`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColorValue {
    Current,
    Rgba(Rgba),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    Normal,
    /// A multiple of the element's font size.
    Number(f32),
    Px(f32),
}

/// `fill` and `stroke`.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    None,
    Color(ColorValue),
    Url(String),
}

/// One function of a `transform` list, lengths resolved against the font size and viewport, angles in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransformOp {
    Translate {
        x: LengthPercentage,
        y: LengthPercentage,
    },
    Scale {
        x: f32,
        y: f32,
    },
    Rotate(f32),
    Skew {
        x: f32,
        y: f32,
    },
    Matrix {
        a: f32,
        b: f32,
        c: f32,
        d: f32,
        e: f32,
        f: f32,
    },
    Translate3d {
        x: LengthPercentage,
        y: LengthPercentage,
        z: f32,
    },
    Scale3d {
        x: f32,
        y: f32,
        z: f32,
    },
    /// A rotation about the axis `(x, y, z)`; `rotateX(a)` is `(1, 0, 0, a)`.
    Rotate3d {
        x: f32,
        y: f32,
        z: f32,
        angle: f32,
    },
    /// `perspective(d)` in px; `perspective(none)` is no op.
    Perspective(f32),
    /// `matrix3d()` in its column-major order.
    Matrix3d([f32; 16]),
}

/// `transform-origin` or `perspective-origin`; `z` is a px offset and stays 0 for `perspective-origin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Origin {
    pub x: LengthPercentage,
    pub y: LengthPercentage,
    pub z: f32,
}

/// The `rotate` property: an angle in radians about the axis `(x, y, z)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisAngle {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub angle: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: ColorValue,
    pub inset: bool,
}

/// One function of a `filter` list. Only the functions the paint stage draws are representable.
#[derive(Clone, Debug, PartialEq)]
pub enum FilterOp {
    Blur(f32),
    /// `amount` is a number (1 for 100%), or degrees for `hue-rotate`.
    Color {
        function: crate::ColorFunction,
        amount: f32,
    },
    DropShadow {
        dx: f32,
        dy: f32,
        blur: f32,
        color: ColorValue,
    },
    /// `url(#id)`: the id of an svg `<filter>` element (the text after the `#`).
    Url(String),
}

/// One `font-variation-settings` entry: an axis tag and its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontVariation {
    pub tag: [u8; 4],
    pub value: f32,
}

/// `font-variant-numeric` features.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NumericFeatures {
    pub tabular: bool,
    pub proportional: bool,
    pub lining: bool,
    pub oldstyle: bool,
    pub slashed_zero: bool,
}

/// `font-variant-ligatures`: each kind on or off, or `None` when the font's default decides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ligatures {
    pub common: Option<bool>,
    pub discretionary: Option<bool>,
    pub historical: Option<bool>,
    pub contextual: Option<bool>,
}

/// One `font-feature-settings` entry: an OpenType tag and its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontFeature {
    pub tag: [u8; 4],
    pub value: u32,
}

/// `text-decoration-line`: which lines are drawn (`blink`, `spelling-error` and `grammar-error` are Unsupported).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextDecorationLine {
    pub underline: bool,
    pub overline: bool,
    pub line_through: bool,
}

impl TextDecorationLine {
    pub fn is_none(self) -> bool {
        self == TextDecorationLine::default()
    }
}

/// `text-decoration-thickness`; a percentage is of the font size and is resolved to px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DecorationThickness {
    #[default]
    Auto,
    FromFont,
    Px(f32),
}

/// `text-underline-offset`; a percentage is of the font size and is resolved to px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum UnderlineOffset {
    #[default]
    Auto,
    Px(f32),
}

/// `vertical-align`. A length or percentage raises the box; a percentage is of the element's own `line-height`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum VerticalAlign {
    #[default]
    Baseline,
    Sub,
    Super,
    TextTop,
    TextBottom,
    Middle,
    Top,
    Bottom,
    Shift(LengthPercentage),
}

macro_rules! keywords {
    ($($(#[$m:meta])* $name:ident { $($var:ident = $kw:literal),+ $(,)? })*) => {$(
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($var),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$var),+];

            pub fn as_css(self) -> &'static str {
                match self { $($name::$var => $kw),+ }
            }

            pub fn from_css(text: &str) -> Option<$name> {
                match text { $($kw => Some($name::$var),)+ _ => None }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                $name::ALL[0]
            }
        }
    )*};
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ListStyleType {
    None,
    #[default]
    Disc,
    Circle,
    Square,
    Decimal,
    DecimalLeadingZero,
    LowerAlpha,
    LowerLatin,
    UpperAlpha,
    UpperLatin,
    LowerRoman,
    UpperRoman,
    Text(String),
}

keywords! {
    ListStylePosition { Outside = "outside", Inside = "inside" }
    QuoteMark { Open = "open-quote", Close = "close-quote", NoOpen = "no-open-quote", NoClose = "no-close-quote" }
    Quotes { Auto = "auto", None = "none" }
    TextOverflow { Clip = "clip", Ellipsis = "ellipsis" }
    PaintOrder { Normal = "normal", Stroke = "stroke" }
    TextAnchor { Start = "start", Middle = "middle", End = "end" }
    DominantBaseline { Auto = "auto", Alphabetic = "alphabetic", Middle = "middle", Central = "central", Hanging = "hanging", Mathematical = "mathematical", Ideographic = "ideographic", TextBeforeEdge = "text-before-edge", TextAfterEdge = "text-after-edge" }
    BackgroundClip { BorderBox = "border-box", PaddingBox = "padding-box", ContentBox = "content-box", Text = "text" }
    Display { Inline = "inline", None = "none", Contents = "contents", Block = "block", Flex = "flex", Grid = "grid", InlineBlock = "inline-block", InlineFlex = "inline-flex", InlineGrid = "inline-grid", ListItem = "list-item", FlowRoot = "flow-root", Table = "table", InlineTable = "inline-table", TableRow = "table-row", TableCell = "table-cell" }
    Position { Static = "static", Relative = "relative", Absolute = "absolute", Fixed = "fixed", Sticky = "sticky" }
    BoxSizing { ContentBox = "content-box", BorderBox = "border-box" }
    Overflow { Visible = "visible", Hidden = "hidden", Clip = "clip", Scroll = "scroll", Auto = "auto" }
    BorderStyle { None = "none", Hidden = "hidden", Dotted = "dotted", Dashed = "dashed", Solid = "solid", Double = "double", Groove = "groove", Ridge = "ridge", Inset = "inset", Outset = "outset" }
    FlexDirection { Row = "row", RowReverse = "row-reverse", Column = "column", ColumnReverse = "column-reverse" }
    FlexWrap { NoWrap = "nowrap", Wrap = "wrap", WrapReverse = "wrap-reverse" }
    /// `align-*` and `justify-*` keywords. `Auto` is valid for the `*-self` properties only.
    Align { Normal = "normal", Auto = "auto", Start = "start", End = "end", FlexStart = "flex-start", FlexEnd = "flex-end", Center = "center", Stretch = "stretch", Baseline = "baseline", SpaceBetween = "space-between", SpaceAround = "space-around", SpaceEvenly = "space-evenly", SelfStart = "self-start", SelfEnd = "self-end", Left = "left", Right = "right" }
    GridAutoFlow { Row = "row", Column = "column", RowDense = "row dense", ColumnDense = "column dense" }
    FontStyle { Normal = "normal", Italic = "italic", Oblique = "oblique" }
    WhiteSpaceCollapse { Collapse = "collapse", Preserve = "preserve", PreserveBreaks = "preserve-breaks", BreakSpaces = "break-spaces" }
    TextWrapMode { Wrap = "wrap", NoWrap = "nowrap" }
    TextWrapStyle { Auto = "auto", Balance = "balance", Pretty = "pretty", Stable = "stable" }
    TextAlign { Start = "start", End = "end", Left = "left", Right = "right", Center = "center", Justify = "justify", MatchParent = "match-parent" }
    TextTransform { None = "none", Uppercase = "uppercase", Lowercase = "lowercase", Capitalize = "capitalize" }
    WordBreak { Normal = "normal", KeepAll = "keep-all", BreakAll = "break-all", BreakWord = "break-word" }
    OverflowWrap { Normal = "normal", Anywhere = "anywhere", BreakWord = "break-word" }
    Visibility { Visible = "visible", Hidden = "hidden", Collapse = "collapse" }
    BlendMode { Normal = "normal", Multiply = "multiply", Screen = "screen", Overlay = "overlay", Darken = "darken", Lighten = "lighten", ColorDodge = "color-dodge", ColorBurn = "color-burn", HardLight = "hard-light", SoftLight = "soft-light", Difference = "difference", Exclusion = "exclusion", Hue = "hue", Saturation = "saturation", Color = "color", Luminosity = "luminosity" }
    Isolation { Auto = "auto", Isolate = "isolate" }
    PointerEvents {
        Auto = "auto", None = "none", VisiblePainted = "visiblepainted", VisibleFill = "visiblefill", VisibleStroke = "visiblestroke",
        Visible = "visible", Painted = "painted", Fill = "fill", Stroke = "stroke", BoundingBox = "bounding-box", All = "all"
    }
    TransformStyle { Flat = "flat", Preserve3d = "preserve-3d" }
    BackfaceVisibility { Visible = "visible", Hidden = "hidden" }
    TextDecorationStyle { Solid = "solid", Double = "double", Dotted = "dotted", Dashed = "dashed", Wavy = "wavy" }
    TextDecorationSkipInk { Auto = "auto", None = "none", All = "all" }
    FillRule { Nonzero = "nonzero", Evenodd = "evenodd" }
    StrokeLinecap { Butt = "butt", Round = "round", Square = "square" }
    StrokeLinejoin { Miter = "miter", Round = "round", Bevel = "bevel", MiterClip = "miter-clip", Arcs = "arcs" }
    /// `crisp-edges` and `pixelated` draw alike in Chrome: nearest neighbour.
    ImageRendering { Auto = "auto", Pixelated = "pixelated", CrispEdges = "crisp-edges" }
    ObjectFit { Fill = "fill", Contain = "contain", Cover = "cover", None = "none", ScaleDown = "scale-down" }
    AnimationDirection { Normal = "normal", Reverse = "reverse", Alternate = "alternate", AlternateReverse = "alternate-reverse" }
    AnimationFillMode { None = "none", Forwards = "forwards", Backwards = "backwards", Both = "both" }
    AnimationPlayState { Running = "running", Paused = "paused" }
    MaskMode { MatchSource = "match-source", Alpha = "alpha", Luminance = "luminance" }
    MaskComposite { Add = "add", Subtract = "subtract", Intersect = "intersect", Exclude = "exclude" }
    /// A geometry box of `mask-clip` and `mask-origin`; `NoClip` is `mask-clip` only.
    MaskBox { BorderBox = "border-box", PaddingBox = "padding-box", ContentBox = "content-box", MarginBox = "margin-box", FillBox = "fill-box", StrokeBox = "stroke-box", ViewBox = "view-box", NoClip = "no-clip" }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Content {
    #[default]
    Normal,
    None,
    Items(Vec<ContentItem>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ContentItem {
    Text(String),
    /// `attr(name, "fallback")`, resolved to `Text` by the cascade.
    Attr(String, String),
    Quote(QuoteMark),
}

impl Content {
    /// The text of a generated box; `None` when the pseudo-element makes no box.
    pub fn text(&self) -> Option<String> {
        match self {
            Content::Items(items) => Some(items.iter().filter_map(|i| if let ContentItem::Text(t) = i { Some(t.as_str()) } else { None }).collect()),
            Content::Normal | Content::None => None,
        }
    }
}

/// One entry of `animation-timing-function`. `Linear` is the text of a `linear()` function, which lightningcss has no type for.
#[derive(Clone, Debug, PartialEq)]
pub enum TimingFunction {
    Css(lightningcss::values::easing::EasingFunction),
    Linear(String),
}

impl TimingFunction {
    pub fn text(&self) -> String {
        use lightningcss::traits::ToCss;
        match self {
            TimingFunction::Css(f) => f.to_css_string(Default::default()).unwrap_or_default(),
            TimingFunction::Linear(text) => text.clone(),
        }
    }
}
