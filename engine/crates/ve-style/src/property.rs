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
