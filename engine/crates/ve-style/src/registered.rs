//! `@property`: custom properties with a type, whether they inherit, and an initial value.

use lightningcss::rules::property::PropertyRule;
use lightningcss::traits::ToCss;
use lightningcss::values::color::{CssColor, RGBA};
pub use lightningcss::values::syntax::{ParsedComponent, SyntaxString};
use lightningcss_parser::{Parser, ParserInput};
use static_self::IntoOwned;

use crate::color::Rgba;
use crate::sheet::printer;

#[derive(Clone, Debug)]
pub struct RegisteredProperty {
    pub name: String,
    pub syntax: SyntaxString,
    pub inherits: bool,
    pub initial: Option<String>,
}

impl RegisteredProperty {
    /// `None`: the rule is invalid, as an initial value may not depend on the element.
    pub(crate) fn from_rule(rule: &PropertyRule) -> Option<RegisteredProperty> {
        if rule.initial_value.as_ref().is_some_and(reads_own_font) {
            return None;
        }
        Some(RegisteredProperty {
            name: rule.name.0.to_string(),
            syntax: rule.syntax.clone(),
            inherits: rule.inherits,
            initial: rule.initial_value.as_ref().and_then(component_text),
        })
    }

    /// `None`: the text does not match the syntax. A value the engine cannot hold is recorded.
    pub fn parse(&self, text: &str) -> Option<ParsedComponent<'static>> {
        let value = self.matched(text);
        match &value {
            Some(v) if reads_own_font(v) => ve_dom::diag::unsupported(&self.name, text, "a length in font units in a registered custom property"),
            None if has_math(text) => ve_dom::diag::unsupported(&self.name, text, "a math function in a registered custom property of this syntax"),
            _ => {}
        }
        value
    }

    fn matched(&self, text: &str) -> Option<ParsedComponent<'static>> {
        let mut input = ParserInput::new(text);
        let mut parser = Parser::new(&mut input);
        let value = self.syntax.parse_value(&mut parser).ok()?;
        parser.expect_exhausted().ok()?;
        Some(value.into_owned())
    }

    /// The computed value of `text`; `None` when it does not match the syntax.
    pub(crate) fn computed(&self, text: &str) -> Option<String> {
        if self.syntax == SyntaxString::Universal {
            return Some(text.to_string());
        }
        component_text(&self.parse(text)?)
    }
}

/// Such a length computes to px on the element that declares it, before a descendant with another font size reads it.
fn reads_own_font(value: &ParsedComponent) -> bool {
    match value {
        ParsedComponent::Length(_) | ParsedComponent::LengthPercentage(_) | ParsedComponent::TransformFunction(_) | ParsedComponent::TransformList(_) => {
            value.to_css_string(printer()).is_ok_and(|t| has_font_unit(&t))
        }
        ParsedComponent::Repeated { components, .. } => components.iter().any(reads_own_font),
        _ => false,
    }
}

fn has_math(text: &str) -> bool {
    ["calc(", "min(", "max(", "clamp(", "round(", "mod(", "rem(", "abs(", "sign("].iter().any(|f| text.contains(f))
}

fn has_font_unit(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).any(|word| {
        word.starts_with(|c: char| c.is_ascii_digit() || c == '.')
            && matches!(word.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.'), "em" | "ex" | "ch" | "cap" | "ic" | "lh")
    })
}

/// A typed value as `getComputedStyle` prints it: a colour as `rgb()`.
pub fn component_text(value: &ParsedComponent) -> Option<String> {
    match value {
        ParsedComponent::Color(c) if !matches!(c, CssColor::CurrentColor) => match RGBA::try_from(c) {
            Ok(c) => Some(crate::typed::rgba_text(Rgba::new(c.red, c.green, c.blue, c.alpha))),
            Err(()) => value.to_css_string(printer()).ok(),
        },
        ParsedComponent::Repeated { components, multiplier } => {
            let parts: Option<Vec<String>> = components.iter().map(component_text).collect();
            let comma = matches!(multiplier, lightningcss::values::syntax::Multiplier::Comma);
            Some(parts?.join(if comma { ", " } else { " " }))
        }
        // lightningcss prints a zero length without its unit, which `calc()` then reads as a number.
        ParsedComponent::Length(_) | ParsedComponent::LengthPercentage(_) => {
            value.to_css_string(printer()).ok().map(|t| if t == "0" { "0px".into() } else { leading_zeros(&t) })
        }
        _ => value.to_css_string(printer()).ok().map(|t| leading_zeros(&t)),
    }
}

/// lightningcss prints `0.5` as `.5`; script reads such as `getComputedStyle` expect the browser's form.
pub fn leading_zeros(css: &str) -> String {
    if css.contains("url(") {
        return css.to_string();
    }
    let mut out = String::with_capacity(css.len() + 2);
    let mut prev = ' ';
    let mut chars = css.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '.' && chars.peek().is_some_and(char::is_ascii_digit) && !prev.is_ascii_digit() {
            out.push('0');
        }
        out.push(c);
        prev = c;
    }
    out
}
