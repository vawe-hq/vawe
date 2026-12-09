macro_rules! properties {
    ($($variant:ident => $name:literal),* $(,)?) => {
        /// The MVP property subset. Shorthands are listed as themselves; expansion to longhands is the cascade's job.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Property { $($variant),* }

        impl Property {
            pub const ALL: &'static [Property] = &[$(Property::$variant),*];

            pub fn name(self) -> &'static str {
                match self { $(Property::$variant => $name),* }
            }

            pub fn from_name(name: &str) -> Option<Property> {
                match name { $($name => Some(Property::$variant),)* _ => None }
            }
        }
    };
}

properties! {
    Background => "background",
    BackgroundColor => "background-color",
    BackgroundImage => "background-image",
    BackgroundSize => "background-size",
    BackgroundPosition => "background-position",
    BackgroundRepeat => "background-repeat",
    Position => "position",
    Inset => "inset",
    Top => "top",
    Left => "left",
    Right => "right",
    Bottom => "bottom",
    Width => "width",
    Height => "height",
    MinHeight => "min-height",
    Margin => "margin",
    MarginTop => "margin-top",
    MarginRight => "margin-right",
    MarginBottom => "margin-bottom",
    MarginLeft => "margin-left",
    Padding => "padding",
    PaddingTop => "padding-top",
    PaddingRight => "padding-right",
    PaddingBottom => "padding-bottom",
    PaddingLeft => "padding-left",
    BoxSizing => "box-sizing",
    Display => "display",
    Gap => "gap",
    AlignItems => "align-items",
    JustifyContent => "justify-content",
    JustifyItems => "justify-items",
    JustifySelf => "justify-self",
    PlaceItems => "place-items",
    PlaceContent => "place-content",
    PlaceSelf => "place-self",
    Flex => "flex",
    FontFamily => "font-family",
    FontSize => "font-size",
    FontWeight => "font-weight",
    FontStyle => "font-style",
    LetterSpacing => "letter-spacing",
    LineHeight => "line-height",
    WhiteSpace => "white-space",
    Color => "color",
    Opacity => "opacity",
    Transform => "transform",
    TransformOrigin => "transform-origin",
    Border => "border",
    BorderRadius => "border-radius",
    Overflow => "overflow",
    ZIndex => "z-index",
    Isolation => "isolation",
    ClipPath => "clip-path",
    BoxShadow => "box-shadow",
    MixBlendMode => "mix-blend-mode",
    Filter => "filter",
    Stroke => "stroke",
    Fill => "fill",
    StrokeWidth => "stroke-width",
    StrokeLinecap => "stroke-linecap",
    StrokeLinejoin => "stroke-linejoin",
    MinWidth => "min-width",
    MaxWidth => "max-width",
    MaxHeight => "max-height",
    AspectRatio => "aspect-ratio",
    FlexDirection => "flex-direction",
    FlexWrap => "flex-wrap",
    FlexGrow => "flex-grow",
    FlexShrink => "flex-shrink",
    FlexBasis => "flex-basis",
    Order => "order",
    RowGap => "row-gap",
    ColumnGap => "column-gap",
    AlignSelf => "align-self",
    AlignContent => "align-content",
    GridTemplateColumns => "grid-template-columns",
    GridTemplateRows => "grid-template-rows",
    GridColumn => "grid-column",
    GridRow => "grid-row",
    GridAutoFlow => "grid-auto-flow",
    GridAutoColumns => "grid-auto-columns",
    GridAutoRows => "grid-auto-rows",
    OverflowX => "overflow-x",
    OverflowY => "overflow-y",
    BorderTopWidth => "border-top-width",
    BorderRightWidth => "border-right-width",
    BorderBottomWidth => "border-bottom-width",
    BorderLeftWidth => "border-left-width",
    BorderTopStyle => "border-top-style",
    BorderRightStyle => "border-right-style",
    BorderBottomStyle => "border-bottom-style",
    BorderLeftStyle => "border-left-style",
    BorderTopColor => "border-top-color",
    BorderRightColor => "border-right-color",
    BorderBottomColor => "border-bottom-color",
    BorderLeftColor => "border-left-color",
    BorderTopLeftRadius => "border-top-left-radius",
    BorderTopRightRadius => "border-top-right-radius",
    BorderBottomRightRadius => "border-bottom-right-radius",
    BorderBottomLeftRadius => "border-bottom-left-radius",
    TextAlign => "text-align",
    Translate => "translate",
    Rotate => "rotate",
    Scale => "scale",
    FontVariantNumeric => "font-variant-numeric",
    PointerEvents => "pointer-events",
    Visibility => "visibility",
    Font => "font",
    BorderWidth => "border-width",
    BorderStyle => "border-style",
    BorderColor => "border-color",
    BorderTop => "border-top",
    BorderRight => "border-right",
    BorderBottom => "border-bottom",
    BorderLeft => "border-left",
    FlexFlow => "flex-flow",
    InsetBlock => "inset-block",
    Animation => "animation",
    AnimationName => "animation-name",
    AnimationDuration => "animation-duration",
    AnimationDelay => "animation-delay",
    AnimationTimingFunction => "animation-timing-function",
    AnimationIterationCount => "animation-iteration-count",
    AnimationDirection => "animation-direction",
    AnimationFillMode => "animation-fill-mode",
    AnimationPlayState => "animation-play-state",
    Cursor => "cursor",
    WillChange => "will-change",
    UserSelect => "user-select",
    TextRendering => "text-rendering",
    Contain => "contain",
    ObjectFit => "object-fit",
    ObjectPosition => "object-position",
    TextTransform => "text-transform",
    VerticalAlign => "vertical-align",
    WordBreak => "word-break",
    OverflowWrap => "overflow-wrap",
    InsetInline => "inset-inline",
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropertyClass {
    Supported(Property),
    /// A custom property (`--x`): stored on `ComputedStyle::custom`, resolved by `var()`.
    Custom(String),
    Unsupported(String),
}

pub fn classify_property(name: &str) -> PropertyClass {
    if name.starts_with("--") {
        return PropertyClass::Custom(name.to_string());
    }
    match Property::from_name(&name.to_ascii_lowercase()) {
        Some(p) => PropertyClass::Supported(p),
        None => PropertyClass::Unsupported(name.to_ascii_lowercase()),
    }
}

impl Property {
    /// A shorthand is expanded to longhands by the cascade and never stored on a `ComputedStyle`.
    pub fn is_shorthand(self) -> bool {
        use Property as P;
        matches!(
            self,
            P::Background | P::Inset | P::InsetBlock | P::InsetInline | P::Margin | P::Padding | P::Gap | P::PlaceItems | P::PlaceContent | P::PlaceSelf | P::Flex | P::FlexFlow | P::Border | P::BorderWidth | P::BorderStyle | P::BorderColor | P::BorderTop | P::BorderRight | P::BorderBottom | P::BorderLeft | P::BorderRadius | P::Overflow | P::Font
        )
    }
}
