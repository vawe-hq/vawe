//! The registry: one table of every supported longhand. It generates `Longhand`, the `ComputedStyle` fields and getters, the
//! initial values, the inherited flags and the copy used by `inherit`, `initial` and `unset`.
//! A property that is not in this table is `Unsupported`; there is no second list.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::types::*;
use super::unsupported::Unsupported;
use crate::{LengthCtx, Rgba};
use lightningcss::properties::masking::ClipPath as CssClipPath;
use lightningcss::values::easing::EasingFunction;
use lightningcss::values::image::Image;

/// The crate that reads a longhand. A longhand with no reader would be accepted and then ignored, so every row names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Consumer {
    Layout,
    Text,
    Paint,
    Comp,
    Anim,
    Images,
    /// `ComputedStyle::contexts` and `used_z_index`.
    Contexts,
    /// The page APIs in `ve-js/js`, through `getComputedStyle`.
    Script,
}

macro_rules! getter {
    (copy, $f:ident, $t:ty) => {
        pub fn $f(&self) -> $t {
            self.$f
        }
    };
    (ref, $f:ident, $t:ty) => {
        pub fn $f(&self) -> &$t {
            &self.$f
        }
    };
}

macro_rules! registry {
    ($($var:ident, $css:literal, $f:ident, $t:ty, $init:expr, $acc:ident, $inh:literal, $consumer:ident;)*) => {
        /// A longhand property. Shorthands have no variant: the cascade expands them before anything is stored.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Longhand { $($var),* }

        impl Longhand {
            pub const ALL: &'static [Longhand] = &[$(Longhand::$var),*];

            pub fn name(self) -> &'static str {
                match self { $(Longhand::$var => $css),* }
            }

            pub fn from_name(name: &str) -> Option<Longhand> {
                match name { $($css => Some(Longhand::$var),)* _ => None }
            }

            /// The name of the `ComputedStyle` getter for this longhand.
            pub fn field(self) -> &'static str {
                match self { $(Longhand::$var => stringify!($f)),* }
            }

            pub fn inherited(self) -> bool {
                match self { $(Longhand::$var => $inh),* }
            }

            pub fn consumer(self) -> Consumer {
                match self { $(Longhand::$var => Consumer::$consumer),* }
            }
        }

        /// The computed style of one element: one typed field per registry row. Fields are readable through the getters only.
        #[derive(Debug)]
        pub struct ComputedStyle {
            $(pub(crate) $f: $t,)*
            pub(crate) custom: Arc<BTreeMap<String, String>>,
            pub(crate) unsupported: Vec<Unsupported>,
            pub(crate) ctx: LengthCtx,
            /// The properties an animation writes on this element now. Web Animations: they act as named by `will-change`.
            pub animated: Vec<String>,
            pub(crate) in_flex_or_grid: bool,
            pub(crate) specified_inline: bool,
        }

        impl Clone for ComputedStyle {
            fn clone(&self) -> Self {
                ComputedStyle { $($f: self.$f.clone(),)* custom: self.custom.clone(), unsupported: self.unsupported.clone(), ctx: self.ctx, animated: self.animated.clone(), in_flex_or_grid: self.in_flex_or_grid, specified_inline: self.specified_inline }
            }

            /// Field by field, so a field's heap buffer is reused: a frame's animated styles are put back this way.
            fn clone_from(&mut self, from: &Self) {
                $(self.$f.clone_from(&from.$f);)*
                self.custom.clone_from(&from.custom);
                self.unsupported.clone_from(&from.unsupported);
                self.ctx = from.ctx;
                self.animated.clone_from(&from.animated);
                self.in_flex_or_grid = from.in_flex_or_grid;
                self.specified_inline = from.specified_inline;
            }
        }

        impl Default for ComputedStyle {
            fn default() -> Self {
                ComputedStyle {
                    $($f: $init,)*
                    custom: Arc::default(),
                    unsupported: Vec::new(),
                    ctx: LengthCtx::default(),
                    animated: Vec::new(),
                    in_flex_or_grid: false,
                    specified_inline: false,
                }
            }
        }

        impl ComputedStyle {
            $(getter!($acc, $f, $t);)*

            /// Takes every inherited longhand from `parent`.
            pub(crate) fn inherit_from(&mut self, parent: &ComputedStyle) {
                $(if $inh { self.$f = parent.$f.clone(); })*
            }

            /// The longhands whose value is not the one in `other`.
            pub fn differing(&self, other: &ComputedStyle) -> Vec<Longhand> {
                let mut out = Vec::new();
                $(if self.$f != other.$f { out.push(Longhand::$var); })*
                out
            }

            /// Copies one longhand from `from` (`inherit` copies from the parent, `initial` from a default style).
            pub(crate) fn copy_longhand(&mut self, from: &ComputedStyle, l: Longhand) {
                match l { $(Longhand::$var => self.$f = from.$f.clone()),* }
            }
        }
    };
}

registry! {
    Display, "display", display, Display, Display::Inline, copy, false, Layout;
    Position, "position", position, Position, Position::Static, copy, false, Layout;
    BoxSizing, "box-sizing", box_sizing, BoxSizing, BoxSizing::ContentBox, copy, false, Layout;
    OverflowX, "overflow-x", overflow_x, Overflow, Overflow::Visible, copy, false, Layout;
    OverflowY, "overflow-y", overflow_y, Overflow, Overflow::Visible, copy, false, Layout;
    Top, "top", top, LengthPercentageAuto, LengthPercentageAuto::Auto, copy, false, Layout;
    Right, "right", right, LengthPercentageAuto, LengthPercentageAuto::Auto, copy, false, Layout;
    Bottom, "bottom", bottom, LengthPercentageAuto, LengthPercentageAuto::Auto, copy, false, Layout;
    Left, "left", left, LengthPercentageAuto, LengthPercentageAuto::Auto, copy, false, Layout;
    Width, "width", width, Size, Size::Auto, copy, false, Layout;
    Height, "height", height, Size, Size::Auto, copy, false, Layout;
    MinWidth, "min-width", min_width, Size, Size::Auto, copy, false, Layout;
    MinHeight, "min-height", min_height, Size, Size::Auto, copy, false, Layout;
    MaxWidth, "max-width", max_width, Size, Size::None, copy, false, Layout;
    MaxHeight, "max-height", max_height, Size, Size::None, copy, false, Layout;
    MarginTop, "margin-top", margin_top, LengthPercentageAuto, LengthPercentageAuto::ZERO, copy, false, Layout;
    MarginRight, "margin-right", margin_right, LengthPercentageAuto, LengthPercentageAuto::ZERO, copy, false, Layout;
    MarginBottom, "margin-bottom", margin_bottom, LengthPercentageAuto, LengthPercentageAuto::ZERO, copy, false, Layout;
    MarginLeft, "margin-left", margin_left, LengthPercentageAuto, LengthPercentageAuto::ZERO, copy, false, Layout;
    PaddingTop, "padding-top", padding_top, LengthPercentage, LengthPercentage::ZERO, copy, false, Layout;
    PaddingRight, "padding-right", padding_right, LengthPercentage, LengthPercentage::ZERO, copy, false, Layout;
    PaddingBottom, "padding-bottom", padding_bottom, LengthPercentage, LengthPercentage::ZERO, copy, false, Layout;
    PaddingLeft, "padding-left", padding_left, LengthPercentage, LengthPercentage::ZERO, copy, false, Layout;
    BorderTopWidth, "border-top-width", border_top_width, f32, 3.0, copy, false, Layout;
    BorderRightWidth, "border-right-width", border_right_width, f32, 3.0, copy, false, Layout;
    BorderBottomWidth, "border-bottom-width", border_bottom_width, f32, 3.0, copy, false, Layout;
    BorderLeftWidth, "border-left-width", border_left_width, f32, 3.0, copy, false, Layout;
    BorderTopStyle, "border-top-style", border_top_style, BorderStyle, BorderStyle::None, copy, false, Paint;
    BorderRightStyle, "border-right-style", border_right_style, BorderStyle, BorderStyle::None, copy, false, Paint;
    BorderBottomStyle, "border-bottom-style", border_bottom_style, BorderStyle, BorderStyle::None, copy, false, Paint;
    BorderLeftStyle, "border-left-style", border_left_style, BorderStyle, BorderStyle::None, copy, false, Paint;
    BorderTopColor, "border-top-color", border_top_color, ColorValue, ColorValue::Current, copy, false, Paint;
    BorderRightColor, "border-right-color", border_right_color, ColorValue, ColorValue::Current, copy, false, Paint;
    BorderBottomColor, "border-bottom-color", border_bottom_color, ColorValue, ColorValue::Current, copy, false, Paint;
    BorderLeftColor, "border-left-color", border_left_color, ColorValue, ColorValue::Current, copy, false, Paint;
    OutlineWidth, "outline-width", outline_width, f32, 3.0, copy, false, Paint;
    OutlineStyle, "outline-style", outline_style, BorderStyle, BorderStyle::None, copy, false, Paint;
    OutlineColor, "outline-color", outline_color, ColorValue, ColorValue::Current, copy, false, Paint;
    OutlineOffset, "outline-offset", outline_offset, f32, 0.0, copy, false, Paint;
    BorderTopLeftRadius, "border-top-left-radius", border_top_left_radius, CornerRadius, CornerRadius::default(), copy, false, Paint;
    BorderTopRightRadius, "border-top-right-radius", border_top_right_radius, CornerRadius, CornerRadius::default(), copy, false, Paint;
    BorderBottomRightRadius, "border-bottom-right-radius", border_bottom_right_radius, CornerRadius, CornerRadius::default(), copy, false, Paint;
    BorderBottomLeftRadius, "border-bottom-left-radius", border_bottom_left_radius, CornerRadius, CornerRadius::default(), copy, false, Paint;
    RowGap, "row-gap", row_gap, LengthPercentage, LengthPercentage::ZERO, copy, false, Layout;
    ColumnGap, "column-gap", column_gap, LengthPercentage, LengthPercentage::ZERO, copy, false, Layout;
    FlexDirection, "flex-direction", flex_direction, FlexDirection, FlexDirection::Row, copy, false, Layout;
    FlexWrap, "flex-wrap", flex_wrap, FlexWrap, FlexWrap::NoWrap, copy, false, Layout;
    FlexGrow, "flex-grow", flex_grow, f32, 0.0, copy, false, Layout;
    FlexShrink, "flex-shrink", flex_shrink, f32, 1.0, copy, false, Layout;
    FlexBasis, "flex-basis", flex_basis, Size, Size::Auto, copy, false, Layout;
    Order, "order", order, i32, 0, copy, false, Layout;
    AlignItems, "align-items", align_items, Align, Align::Normal, copy, false, Layout;
    AlignSelf, "align-self", align_self, Align, Align::Auto, copy, false, Layout;
    AlignContent, "align-content", align_content, Align, Align::Normal, copy, false, Layout;
    JustifyItems, "justify-items", justify_items, Align, Align::Normal, copy, false, Layout;
    JustifySelf, "justify-self", justify_self, Align, Align::Auto, copy, false, Layout;
    JustifyContent, "justify-content", justify_content, Align, Align::Normal, copy, false, Layout;
    AspectRatio, "aspect-ratio", aspect_ratio, Option<f32>, None, copy, false, Layout;
    GridTemplateColumns, "grid-template-columns", grid_template_columns, String, String::new(), ref, false, Layout;
    GridTemplateRows, "grid-template-rows", grid_template_rows, String, String::new(), ref, false, Layout;
    GridAutoColumns, "grid-auto-columns", grid_auto_columns, String, String::new(), ref, false, Layout;
    GridAutoRows, "grid-auto-rows", grid_auto_rows, String, String::new(), ref, false, Layout;
    GridAutoFlow, "grid-auto-flow", grid_auto_flow, GridAutoFlow, GridAutoFlow::Row, copy, false, Layout;
    GridRowStart, "grid-row-start", grid_row_start, String, String::new(), ref, false, Layout;
    GridRowEnd, "grid-row-end", grid_row_end, String, String::new(), ref, false, Layout;
    GridColumnStart, "grid-column-start", grid_column_start, String, String::new(), ref, false, Layout;
    GridColumnEnd, "grid-column-end", grid_column_end, String, String::new(), ref, false, Layout;
    FontFamily, "font-family", font_family, Vec<String>, vec!["serif".to_string()], ref, true, Text;
    FontSize, "font-size", font_size, f32, 16.0, copy, true, Text;
    FontWeight, "font-weight", font_weight, f32, 400.0, copy, true, Text;
    FontStyle, "font-style", font_style, FontStyle, FontStyle::Normal, copy, true, Text;
    LetterSpacing, "letter-spacing", letter_spacing, f32, 0.0, copy, true, Text;
    LineHeight, "line-height", line_height, LineHeight, LineHeight::Normal, copy, true, Text;
    WhiteSpaceCollapse, "white-space-collapse", white_space_collapse, WhiteSpaceCollapse, WhiteSpaceCollapse::Collapse, copy, true, Text;
    TextWrapMode, "text-wrap-mode", text_wrap_mode, TextWrapMode, TextWrapMode::Wrap, copy, true, Text;
    TextWrapStyle, "text-wrap-style", text_wrap_style, TextWrapStyle, TextWrapStyle::Auto, copy, true, Text;
    TextAlign, "text-align", text_align, TextAlign, TextAlign::Start, copy, true, Text;
    TextTransform, "text-transform", text_transform, TextTransform, TextTransform::None, copy, true, Text;
    WordBreak, "word-break", word_break, WordBreak, WordBreak::Normal, copy, true, Text;
    OverflowWrap, "overflow-wrap", overflow_wrap, OverflowWrap, OverflowWrap::Normal, copy, true, Text;
    FontVariantNumeric, "font-variant-numeric", font_variant_numeric, NumericFeatures, NumericFeatures::default(), copy, true, Text;
    WordSpacing, "word-spacing", word_spacing, f32, 0.0, copy, true, Text;
    FontStretch, "font-stretch", font_stretch, f32, 100.0, copy, true, Text;
    FontVariantLigatures, "font-variant-ligatures", font_variant_ligatures, Ligatures, Ligatures::default(), copy, true, Text;
    FontFeatureSettings, "font-feature-settings", font_feature_settings, Vec<FontFeature>, Vec::new(), ref, true, Text;
    FontVariationSettings, "font-variation-settings", font_variation_settings, Vec<FontVariation>, Vec::new(), ref, true, Text;
    VerticalAlign, "vertical-align", vertical_align, VerticalAlign, VerticalAlign::Baseline, copy, false, Text;
    TextDecorationLine, "text-decoration-line", text_decoration_line, TextDecorationLine, TextDecorationLine::default(), copy, false, Paint;
    TextDecorationStyle, "text-decoration-style", text_decoration_style, TextDecorationStyle, TextDecorationStyle::Solid, copy, false, Paint;
    TextDecorationColor, "text-decoration-color", text_decoration_color, ColorValue, ColorValue::Current, copy, false, Paint;
    TextDecorationThickness, "text-decoration-thickness", text_decoration_thickness, DecorationThickness, DecorationThickness::Auto, copy, false, Paint;
    TextUnderlineOffset, "text-underline-offset", text_underline_offset, UnderlineOffset, UnderlineOffset::Auto, copy, true, Paint;
    TextDecorationSkipInk, "text-decoration-skip-ink", text_decoration_skip_ink, TextDecorationSkipInk, TextDecorationSkipInk::Auto, copy, true, Paint;
    Color, "color", color, Rgba, Rgba::BLACK, copy, true, Paint;
    Content, "content", content, Content, Content::Normal, ref, false, Layout;
    Quotes, "quotes", quotes, Quotes, Quotes::Auto, copy, true, Layout;
    ListStyleType, "list-style-type", list_style_type, ListStyleType, ListStyleType::Disc, ref, true, Layout;
    ListStylePosition, "list-style-position", list_style_position, ListStylePosition, ListStylePosition::Outside, copy, true, Layout;
    TextOverflow, "text-overflow", text_overflow, TextOverflow, TextOverflow::Clip, copy, false, Layout;
    BackgroundClip, "background-clip", background_clip, Vec<BackgroundClip>, vec![BackgroundClip::BorderBox], ref, false, Paint;
    TextFillColor, "-webkit-text-fill-color", text_fill_color, ColorValue, ColorValue::Current, copy, true, Paint;
    TextStrokeWidth, "-webkit-text-stroke-width", text_stroke_width, f32, 0.0, copy, true, Paint;
    TextStrokeColor, "-webkit-text-stroke-color", text_stroke_color, ColorValue, ColorValue::Current, copy, true, Paint;
    PaintOrder, "paint-order", paint_order, PaintOrder, PaintOrder::Normal, copy, true, Paint;
    TextShadow, "text-shadow", text_shadow, Vec<Shadow>, Vec::new(), ref, true, Paint;
    Opacity, "opacity", opacity, f32, 1.0, copy, false, Paint;
    Transform, "transform", transform, Vec<TransformOp>, Vec::new(), ref, false, Paint;
    Translate, "translate", translate, Option<(LengthPercentage, LengthPercentage, f32)>, None, copy, false, Paint;
    Rotate, "rotate", rotate, Option<AxisAngle>, None, copy, false, Paint;
    Scale, "scale", scale, Option<(f32, f32, f32)>, None, copy, false, Paint;
    Contain, "contain", contain, Containment, Containment::default(), copy, false, Layout;
    WillChange, "will-change", will_change, Vec<String>, Vec::new(), ref, false, Contexts;
    TransformOrigin, "transform-origin", transform_origin, Origin, Origin { x: LengthPercentage::percent(50.0), y: LengthPercentage::percent(50.0), z: 0.0 }, copy, false, Paint;
    Perspective, "perspective", perspective, Option<f32>, None, copy, false, Paint;
    PerspectiveOrigin, "perspective-origin", perspective_origin, Origin, Origin { x: LengthPercentage::percent(50.0), y: LengthPercentage::percent(50.0), z: 0.0 }, copy, false, Paint;
    TransformStyle, "transform-style", transform_style, TransformStyle, TransformStyle::Flat, copy, false, Paint;
    BackfaceVisibility, "backface-visibility", backface_visibility, BackfaceVisibility, BackfaceVisibility::Visible, copy, false, Paint;
    BackdropFilter, "backdrop-filter", backdrop_filter, Vec<FilterOp>, Vec::new(), ref, false, Paint;
    Filter, "filter", filter, Vec<FilterOp>, Vec::new(), ref, false, Paint;
    BoxShadow, "box-shadow", box_shadow, Vec<Shadow>, Vec::new(), ref, false, Paint;
    ClipPath, "clip-path", clip_path, Option<CssClipPath<'static>>, None, ref, false, Paint;
    MixBlendMode, "mix-blend-mode", mix_blend_mode, BlendMode, BlendMode::Normal, copy, false, Paint;
    Isolation, "isolation", isolation, Isolation, Isolation::Auto, copy, false, Paint;
    PointerEvents, "pointer-events", pointer_events, PointerEvents, PointerEvents::Auto, copy, true, Script;
    ZIndex, "z-index", z_index, Option<i32>, None, copy, false, Contexts;
    Visibility, "visibility", visibility, Visibility, Visibility::Visible, copy, true, Paint;
    BackgroundColor, "background-color", background_color, ColorValue, ColorValue::Rgba(Rgba::TRANSPARENT), copy, false, Paint;
    BackgroundImage, "background-image", background_image, Vec<Image<'static>>, Vec::new(), ref, false, Paint;
    BackgroundPositionX, "background-position-x", background_position_x, Vec<LengthPercentage>, vec![LengthPercentage::ZERO], ref, false, Paint;
    BackgroundPositionY, "background-position-y", background_position_y, Vec<LengthPercentage>, vec![LengthPercentage::ZERO], ref, false, Paint;
    BackgroundSize, "background-size", background_size, Vec<BackgroundSize>, vec![BackgroundSize::Explicit(SizeSide::Auto, SizeSide::Auto)], ref, false, Paint;
    BackgroundRepeat, "background-repeat", background_repeat, Vec<BackgroundRepeat>, vec![BackgroundRepeat { x: RepeatAxis::Repeat, y: RepeatAxis::Repeat }], ref, false, Paint;
    MaskImage, "mask-image", mask_image, Vec<Image<'static>>, Vec::new(), ref, false, Paint;
    MaskPosition, "mask-position", mask_position, Vec<Offset2>, vec![Offset2 { x: LengthPercentage::ZERO, y: LengthPercentage::ZERO }], ref, false, Paint;
    MaskSize, "mask-size", mask_size, Vec<BackgroundSize>, vec![BackgroundSize::Explicit(SizeSide::Auto, SizeSide::Auto)], ref, false, Paint;
    MaskRepeat, "mask-repeat", mask_repeat, Vec<BackgroundRepeat>, vec![BackgroundRepeat { x: RepeatAxis::Repeat, y: RepeatAxis::Repeat }], ref, false, Paint;
    MaskMode, "mask-mode", mask_mode, Vec<MaskMode>, vec![MaskMode::MatchSource], ref, false, Paint;
    MaskComposite, "mask-composite", mask_composite, Vec<MaskComposite>, vec![MaskComposite::Add], ref, false, Paint;
    MaskClip, "mask-clip", mask_clip, Vec<MaskBox>, vec![MaskBox::BorderBox], ref, false, Paint;
    MaskOrigin, "mask-origin", mask_origin, Vec<MaskBox>, vec![MaskBox::BorderBox], ref, false, Paint;
    ObjectPosition, "object-position", object_position, Offset2, Offset2 { x: LengthPercentage::percent(50.0), y: LengthPercentage::percent(50.0) }, copy, false, Images;
    Fill, "fill", fill, Paint, Paint::Color(ColorValue::Rgba(Rgba::BLACK)), ref, true, Paint;
    Stroke, "stroke", stroke, Paint, Paint::None, ref, true, Paint;
    StrokeWidth, "stroke-width", stroke_width, f32, 1.0, copy, true, Paint;
    FillOpacity, "fill-opacity", fill_opacity, f32, 1.0, copy, true, Paint;
    FillRule, "fill-rule", fill_rule, FillRule, FillRule::Nonzero, copy, true, Paint;
    StrokeOpacity, "stroke-opacity", stroke_opacity, f32, 1.0, copy, true, Paint;
    StrokeMiterlimit, "stroke-miterlimit", stroke_miterlimit, f32, 4.0, copy, true, Paint;
    StopColor, "stop-color", stop_color, ColorValue, ColorValue::Rgba(Rgba::BLACK), copy, false, Paint;
    StopOpacity, "stop-opacity", stop_opacity, f32, 1.0, copy, false, Paint;
    TextAnchor, "text-anchor", text_anchor, TextAnchor, TextAnchor::Start, copy, true, Paint;
    DominantBaseline, "dominant-baseline", dominant_baseline, DominantBaseline, DominantBaseline::Auto, copy, true, Paint;
    StrokeLinecap, "stroke-linecap", stroke_linecap, StrokeLinecap, StrokeLinecap::Butt, copy, true, Paint;
    StrokeLinejoin, "stroke-linejoin", stroke_linejoin, StrokeLinejoin, StrokeLinejoin::Miter, copy, true, Paint;
    StrokeDasharray, "stroke-dasharray", stroke_dasharray, Vec<f32>, Vec::new(), ref, true, Paint;
    StrokeDashoffset, "stroke-dashoffset", stroke_dashoffset, f32, 0.0, copy, true, Paint;
    ImageRendering, "image-rendering", image_rendering, ImageRendering, ImageRendering::Auto, copy, true, Paint;
    ObjectFit, "object-fit", object_fit, ObjectFit, ObjectFit::Fill, copy, false, Images;
    AnimationName, "animation-name", animation_name, Vec<String>, Vec::new(), ref, false, Anim;
    AnimationDuration, "animation-duration", animation_duration, Vec<f32>, vec![0.0], ref, false, Anim;
    AnimationDelay, "animation-delay", animation_delay, Vec<f32>, vec![0.0], ref, false, Anim;
    AnimationTimingFunction, "animation-timing-function", animation_timing_function, Vec<TimingFunction>, vec![TimingFunction::Css(EasingFunction::Ease)], ref, false, Anim;
    AnimationIterationCount, "animation-iteration-count", animation_iteration_count, Vec<f32>, vec![1.0], ref, false, Anim;
    AnimationDirection, "animation-direction", animation_direction, Vec<AnimationDirection>, vec![AnimationDirection::Normal], ref, false, Anim;
    AnimationFillMode, "animation-fill-mode", animation_fill_mode, Vec<AnimationFillMode>, vec![AnimationFillMode::None], ref, false, Anim;
    AnimationPlayState, "animation-play-state", animation_play_state, Vec<AnimationPlayState>, vec![AnimationPlayState::Running], ref, false, Anim;
}

/// Properties the engine accepts and has no effect to draw: they change nothing in a still frame. Anything else that is not in
/// the registry is `Unsupported`.
pub const INERT: &[&str] = &[
    "cursor",
    "user-select",
    "-webkit-user-select",
    "-webkit-user-drag",
    "-webkit-touch-callout",
    "text-rendering",
    "-webkit-font-smoothing",
    "-moz-osx-font-smoothing",
    "font-synthesis",
    "scroll-behavior",
    "-webkit-tap-highlight-color",
    // Input, scrolling and the caret. The reference Chrome hides its scrollbars.
    "touch-action",
    "caret",
    "caret-color",
    "caret-animation",
    "caret-shape",
    "interactivity",
    "interest-delay",
    "interest-delay-start",
    "interest-delay-end",
    "scroll-margin",
    "scroll-margin-top",
    "scroll-margin-right",
    "scroll-margin-bottom",
    "scroll-margin-left",
    "scroll-margin-block",
    "scroll-margin-block-start",
    "scroll-margin-block-end",
    "scroll-margin-inline",
    "scroll-margin-inline-start",
    "scroll-margin-inline-end",
    "scroll-padding",
    "scroll-padding-top",
    "scroll-padding-right",
    "scroll-padding-bottom",
    "scroll-padding-left",
    "scroll-padding-block",
    "scroll-padding-block-start",
    "scroll-padding-block-end",
    "scroll-padding-inline",
    "scroll-padding-inline-start",
    "scroll-padding-inline-end",
    "scroll-snap-type",
    "scroll-snap-align",
    "scroll-snap-stop",
    "overscroll-behavior",
    "overscroll-behavior-x",
    "overscroll-behavior-y",
    "overscroll-behavior-block",
    "overscroll-behavior-inline",
    "scrollbar-width",
    "scrollbar-color",
    "scrollbar-gutter",
    // Pages of paper, spoken text and forced colors.
    "break-before",
    "break-after",
    "break-inside",
    "page-break-before",
    "page-break-after",
    "page-break-inside",
    "orphans",
    "widows",
    "page",
    "print-color-adjust",
    "-webkit-print-color-adjust",
    "speak",
    "speak-as",
    "forced-color-adjust",
];

const HOLDERS: &[&str] = &[
    "transform",
    "translate",
    "rotate",
    "scale",
    "perspective",
    "transform-style",
    "filter",
    "backdrop-filter",
    "contain",
    "offset",
    "offset-path",
    "offset-position",
];
const STACKERS: &[&str] = &[
    "opacity",
    "mask",
    "mask-image",
    "-webkit-mask",
    "-webkit-mask-image",
    "clip-path",
    "mix-blend-mode",
    "isolation",
    "position",
    "-webkit-box-reflect",
    "view-transition-name",
];

impl ComputedStyle {
    /// Whether `will-change` or an animation names one of these properties.
    pub fn will_change_any(&self, names: &[&str]) -> bool {
        self.will_change().iter().chain(&self.animated).any(|w| names.contains(&w.as_str()))
    }

    /// The one rule for stacking contexts and containing blocks. tests/css/contexts.json holds Chrome's answers.
    pub fn contexts(&self) -> Contexts {
        let holds_fixed = !self.transform.is_empty()
            || self.translate.is_some()
            || self.rotate.is_some()
            || self.scale.is_some()
            || self.perspective.is_some()
            || self.transform_style == TransformStyle::Preserve3d
            || !self.filter.is_empty()
            || !self.backdrop_filter.is_empty()
            || self.contain.layout
            || self.contain.paint
            || self.will_change_any(HOLDERS);
        let stacks = holds_fixed
            || matches!(self.position, Position::Fixed | Position::Sticky)
            || self.used_z_index().is_some()
            || self.opacity < 1.0
            || self.mask_image.iter().any(|i| !matches!(i, Image::None))
            || self.clip_path.is_some()
            || self.mix_blend_mode != BlendMode::Normal
            || self.isolation == Isolation::Isolate
            || self.will_change_any(STACKERS);
        let holds_absolute = holds_fixed || self.position != Position::Static || self.will_change_any(&["position"]);
        Contexts { stacks, holds_absolute, holds_fixed }
    }

    /// `z-index` applies to positioned boxes and to flex and grid items.
    pub fn used_z_index(&self) -> Option<i32> {
        self.z_index().filter(|_| self.position != Position::Static || self.in_flex_or_grid)
    }

    /// Whether `display` was inline-level before the box became block-level. An out-of-flow box starts where the inline box would have.
    pub fn specified_inline(&self) -> bool {
        self.specified_inline
    }

    /// A `ColorValue` as sRGB: `currentcolor` takes this element's `color`.
    pub fn resolve_color(&self, c: ColorValue) -> Rgba {
        match c {
            ColorValue::Current => self.color,
            ColorValue::Rgba(rgba) => rgba,
        }
    }

    /// The length context (font size, root font size, viewport) that was in force when this style was computed. Use it with
    /// `typed::resolve_lp` on a lightningcss length inside `background_image` or `clip_path`.
    pub fn length_ctx(&self) -> LengthCtx {
        self.ctx
    }

    /// Custom property (`--x`) value, resolved.
    pub fn custom(&self, name: &str) -> Option<&str> {
        self.custom.get(name).map(String::as_str)
    }

    pub fn custom_map(&self) -> Arc<BTreeMap<String, String>> {
        self.custom.clone()
    }

    /// Declarations on this element that the engine does not support. A render with any of these is wrong.
    pub fn unsupported(&self) -> &[Unsupported] {
        &self.unsupported
    }
}
