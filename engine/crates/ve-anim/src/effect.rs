//! A keyframe effect: normalised keyframes (offsets, easing), per-property tracks, and sampling at a progress.

use crate::css::split_top;
use crate::custom::{CustomPage, CustomTrack};
use crate::easing::Easing;
use crate::timing::Timing;
use crate::value::{AnimValue, camel_to_kebab, interpolate};
use lightningcss::properties::{Property as P, PropertyId};
use lightningcss::values::color::RGBA;
use std::collections::BTreeSet;
use std::sync::Arc;
use ve_dom::NodeId;
use ve_style::registered::RegisteredProperty;
use ve_style::typed::{ComputedStyle, Longhand, parse_declaration, unalias, wide_longhands};

/// What the effect needs from the style system while it samples.
pub trait SampleContext {
    /// The computed value of custom property `name` on `node` (for `var()` in keyframe values).
    fn custom_property(&self, node: NodeId, name: &str) -> Option<String>;
    /// The value of `prop` on `node` without animations: the implicit 0% and 100% keyframe of a track that lacks them.
    fn underlying(&self, node: NodeId, prop: &str) -> Option<String>;
    /// The computed text of `value` on `node`; `None` when the caller has no styles.
    fn computed(&self, _node: NodeId, _value: &P<'static>) -> Option<String> {
        None
    }
    /// The element `inherit` reads from.
    fn parent(&self, _node: NodeId) -> Option<NodeId> {
        None
    }
    /// The `@property` rule of a custom property.
    fn registered(&self, _name: &str) -> Option<Arc<RegisteredProperty>> {
        None
    }
}

pub struct NoContext;

impl SampleContext for NoContext {
    fn custom_property(&self, _: NodeId, _: &str) -> Option<String> {
        None
    }
    fn underlying(&self, _: NodeId, _: &str) -> Option<String> {
        None
    }
}

/// One keyframe as the caller wrote it. Property names may be camelCase.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyframeInput {
    pub offset: Option<f64>,
    pub easing: Option<String>,
    pub composite: Option<String>,
    pub props: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct Keyframe {
    pub offset: Option<f64>,
    pub computed_offset: f64,
    pub easing: Easing,
    pub easing_text: String,
    pub composite: String,
    pub props: Vec<(String, String)>,
}

/// A keyframe value of one longhand. A value with `var()`, `inherit`, `initial` or `unset` is parsed per sample, and again only when its text changes.
#[derive(Clone, Debug)]
enum FrameValue {
    Parsed(P<'static>),
    Var { text: String, last: Option<(String, Option<P<'static>>)> },
}

#[derive(Clone, Debug)]
struct TrackFrame {
    offset: f64,
    value: FrameValue,
    easing: Easing,
}

#[derive(Clone, Debug)]
struct Track {
    prop: String,
    frames: Vec<TrackFrame>,
    memo: Option<Memo>,
}

/// A track's last sample and what it was made from. A glyph that waits for its delay or is held by `fill` gives the same value every frame.
#[derive(Clone, Debug)]
struct Memo {
    progress: u64,
    underlying: Option<String>,
    value: Option<P<'static>>,
}

#[derive(Clone, Debug)]
pub struct Effect {
    pub target: Option<NodeId>,
    pub timing: Timing,
    pub composite: String,
    keyframes: Vec<Keyframe>,
    tracks: Vec<Track>,
    custom: Vec<CustomTrack>,
    default_easing: Easing,
}

pub fn normalize_keyframes(inputs: &[KeyframeInput], default_easing: &Easing) -> Result<Vec<Keyframe>, String> {
    let mut last = f64::MIN;
    for k in inputs {
        if let Some(o) = k.offset {
            if !(0.0..=1.0).contains(&o) || o.is_nan() {
                return Err("keyframe offsets must be between 0 and 1".into());
            }
            if o < last {
                return Err("keyframe offsets must be in ascending order".into());
            }
            last = o;
        }
    }
    let n = inputs.len();
    let mut offsets: Vec<Option<f64>> = inputs.iter().map(|k| k.offset).collect();
    if n > 0 {
        if n == 1 {
            offsets[0] = offsets[0].or(Some(1.0));
        } else {
            offsets[0] = offsets[0].or(Some(0.0));
            offsets[n - 1] = offsets[n - 1].or(Some(1.0));
        }
    }
    let mut i = 0;
    while i < n {
        if offsets[i].is_some() {
            i += 1;
            continue;
        }
        let start = i - 1;
        let mut end = i;
        while offsets[end].is_none() {
            end += 1;
        }
        let (a, b) = (offsets[start].unwrap(), offsets[end].unwrap());
        for (k, slot) in offsets.iter_mut().enumerate().take(end).skip(start + 1) {
            *slot = Some(a + (b - a) * (k - start) as f64 / (end - start) as f64);
        }
        i = end;
    }
    inputs
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let (easing, easing_text) = match &k.easing {
                Some(t) => (Easing::parse(t).ok_or_else(|| format!("invalid easing: {t}"))?, t.clone()),
                None => (default_easing.clone(), default_easing.text()),
            };
            let composite = match k.composite.as_deref() {
                None | Some("auto") => "auto".to_string(),
                Some(c @ ("replace" | "add" | "accumulate")) => c.to_string(),
                Some(c) => return Err(format!("invalid composite: {c}")),
            };
            Ok(Keyframe {
                offset: k.offset,
                computed_offset: offsets[i].unwrap(),
                easing,
                easing_text,
                composite,
                props: k.props.iter().filter(|(_, v)| !is_invalid_number(v)).map(|(p, v)| (camel_to_kebab(p), v.clone())).collect(),
            })
        })
        .collect()
}

impl Effect {
    pub fn new(target: Option<NodeId>, inputs: &[KeyframeInput], timing: Timing, default_easing: Easing) -> Result<Effect, String> {
        timing.validate()?;
        let keyframes = normalize_keyframes(inputs, &default_easing)?;
        let mut effect = Effect { target, timing, composite: "replace".into(), keyframes: vec![], tracks: vec![], custom: vec![], default_easing };
        effect.set_keyframes_normalized(keyframes);
        Ok(effect)
    }

    pub fn set_keyframes(&mut self, inputs: &[KeyframeInput]) -> Result<(), String> {
        let keyframes = normalize_keyframes(inputs, &self.default_easing)?;
        self.set_keyframes_normalized(keyframes);
        Ok(())
    }

    fn set_keyframes_normalized(&mut self, keyframes: Vec<Keyframe>) {
        let mut names: Vec<String> = Vec::new();
        let mut per_keyframe: Vec<Vec<(String, FrameValue)>> = Vec::with_capacity(keyframes.len());
        for k in &keyframes {
            let values = keyframe_values(&k.props);
            for (name, _) in &values {
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
            per_keyframe.push(values);
        }
        self.tracks = names
            .into_iter()
            .map(|prop| {
                let frames = keyframes
                    .iter()
                    .zip(&per_keyframe)
                    .filter_map(|(k, values)| {
                        values.iter().find(|(p, _)| *p == prop).map(|(_, v)| TrackFrame {
                            offset: k.computed_offset,
                            value: v.clone(),
                            easing: k.easing.clone(),
                        })
                    })
                    .collect();
                Track { prop, frames, memo: None }
            })
            .collect();
        self.custom = custom_tracks(&keyframes);
        self.keyframes = keyframes;
    }

    pub fn keyframes(&self) -> &[Keyframe] {
        &self.keyframes
    }

    /// The keyframes of a CSS animation as `getKeyframes()` gives them: computed longhands, with the 0% and 100% the rule leaves out.
    pub fn computed_keyframes(&self, ctx: &dyn SampleContext) -> Vec<Keyframe> {
        let Some(node) = self.target else { return self.keyframes.clone() };
        let computed = |k: &Keyframe| Keyframe { easing_text: k.easing.text(), props: computed_props(&k.props, node, ctx), ..k.clone() };
        let mut out: Vec<Keyframe> = self.keyframes.iter().map(computed).collect();
        for edge in [0.0, 1.0] {
            let stated = |name: &str| out.iter().any(|k| k.computed_offset == edge && k.props.iter().any(|(p, _)| p == name));
            let missing = self.tracks.iter().filter(|t| !stated(&t.prop));
            let props: Vec<(String, String)> = missing.filter_map(|t| Some((t.prop.clone(), ctx.underlying(node, &t.prop)?))).collect();
            if props.is_empty() {
                continue;
            }
            if let Some(k) = out.iter_mut().find(|k| k.computed_offset == edge) {
                k.props.extend(props);
                continue;
            }
            let (easing, composite) = (self.default_easing.clone(), "auto".to_string());
            let implied = Keyframe { offset: Some(edge), computed_offset: edge, easing_text: easing.text(), easing, composite, props };
            out.insert(if edge == 0.0 { 0 } else { out.len() }, implied);
        }
        out
    }

    pub fn properties(&self) -> Vec<&str> {
        let set: BTreeSet<&str> = self.tracks.iter().map(|t| t.prop.as_str()).chain(self.custom_names()).collect();
        set.into_iter().collect()
    }

    pub(crate) fn custom_names(&self) -> impl Iterator<Item = &str> {
        self.custom.iter().map(|t| t.name.as_str())
    }

    /// The custom properties at `progress`: name, value, and whether the value was read from the page.
    pub(crate) fn sample_custom(&self, progress: f64, ctx: &dyn SampleContext, out: &mut Vec<(String, String, bool)>) {
        let Some(target) = self.target else { return };
        for track in &self.custom {
            let reads_page = std::cell::Cell::new(false);
            let value = |name: &str| {
                reads_page.set(true);
                ctx.custom_property(target, name)
            };
            let page = CustomPage { value: &value, registered: ctx.registered(&track.name) };
            if let Some(v) = track.sample(progress, &self.default_easing, &page) {
                out.push((track.name.clone(), v, reads_page.get()));
            }
        }
    }

    /// Values of every track at `progress` (the transformed progress of the timing model).
    pub fn sample(&mut self, progress: f64, ctx: &dyn SampleContext, out: &mut Vec<(String, AnimValue)>) {
        let Effect { target, tracks, default_easing, .. } = self;
        let target = *target;
        let read_current = std::cell::Cell::new(false);
        let current = || {
            read_current.set(true);
            let text = ctx.underlying(target?, "color")?;
            match parse_longhand("color", &text)? {
                P::Color(c) => RGBA::try_from(&c).ok(),
                _ => None,
            }
        };
        for track in tracks.iter_mut() {
            if track.frames.is_empty() {
                continue;
            }
            let first_offset = track.frames[0].offset;
            let last_offset = track.frames[track.frames.len() - 1].offset;
            let underlying = if first_offset > 0.0 || last_offset < 1.0 { target.and_then(|n| ctx.underlying(n, &track.prop)) } else { None };
            let mut vars_changed = false;
            for f in track.frames.iter_mut() {
                vars_changed |= resolve_vars(f, &track.prop, target, ctx);
            }
            if !vars_changed
                && let Some(memo) = &track.memo
                && memo.progress == progress.to_bits()
                && memo.underlying == underlying
            {
                if let Some(v) = &memo.value {
                    out.push((track.prop.clone(), AnimValue::new(v.clone())));
                }
                continue;
            }
            read_current.set(false);
            let value = sample_track(track, underlying.as_deref(), default_easing, progress, &current);
            track.memo = (!read_current.get()).then(|| Memo { progress: progress.to_bits(), underlying, value: value.clone() });
            if let Some(v) = value {
                out.push((track.prop.clone(), AnimValue::new(v)));
            }
        }
    }
}

fn custom_tracks(keyframes: &[Keyframe]) -> Vec<CustomTrack> {
    let mut out: Vec<CustomTrack> = Vec::new();
    for k in keyframes {
        for (name, text) in k.props.iter().filter(|(n, _)| n.starts_with("--")) {
            if is_wide(text) || text.trim().to_ascii_lowercase().starts_with("revert") {
                ve_dom::diag::unsupported(name, text, "this keyword in a custom property keyframe");
            }
            let at = out.iter().position(|t| t.name == *name).unwrap_or_else(|| {
                out.push(CustomTrack { name: name.clone(), frames: Vec::new() });
                out.len() - 1
            });
            out[at].frames.push((k.computed_offset, text.trim().to_string(), k.easing.clone()));
        }
    }
    out
}

/// The longhands one keyframe declares, shorthands expanded; a later declaration of a longhand replaces an earlier one.
fn keyframe_values(props: &[(String, String)]) -> Vec<(String, FrameValue)> {
    let mut out: Vec<(String, FrameValue)> = Vec::new();
    let mut set = |name: String, value: FrameValue| match out.iter_mut().find(|(n, _)| *n == name) {
        Some(slot) => slot.1 = value,
        None => out.push((name, value)),
    };
    let named = props.iter().flat_map(|(name, text)| match unalias(name, text) {
        Some(Ok(list)) if list.len() == 1 || !text.contains("var(") => list,
        _ => vec![(name.clone(), text.clone())],
    });
    for (name, text) in named {
        let (name, text) = (name.as_str(), text.as_str());
        if name.starts_with("--") || name == "offset" || name == "easing" || name == "composite" {
            continue;
        }
        if is_wide(text) {
            let longhands: Vec<String> = wide_longhands(name).into_iter().filter(|n| Longhand::from_name(n).is_some()).collect();
            if longhands.is_empty() {
                ve_dom::diag::unsupported(name, text, "not an animatable property");
            }
            for l in longhands {
                set(l, FrameValue::Var { text: text.trim().to_ascii_lowercase(), last: None });
            }
            continue;
        }
        if text.contains("var(") {
            if PropertyId::from(name).longhands().is_some() {
                ve_dom::diag::unsupported(name, text, "var() inside a shorthand keyframe value");
            } else if Longhand::from_name(name).is_none() {
                ve_dom::diag::unsupported(name, text, "not an animatable property");
            } else {
                set(name.to_string(), FrameValue::Var { text: text.to_string(), last: None });
            }
            continue;
        }
        match parse_declaration(name, text) {
            Ok(list) => {
                for p in list {
                    let key = p.property_id().name().to_string();
                    if Longhand::from_name(&key).is_none() {
                        ve_dom::diag::unsupported(&key, text, "not an animatable property");
                    } else {
                        set(key, FrameValue::Parsed(p));
                    }
                }
            }
            Err(reason) => ve_dom::diag::unsupported(name, text, &reason),
        }
    }
    out
}

/// What one keyframe declares, as computed text on `node`: longhands, and custom properties with their `var()`s read.
fn computed_props(props: &[(String, String)], node: NodeId, ctx: &dyn SampleContext) -> Vec<(String, String)> {
    let custom = props.iter().filter(|(name, _)| name.starts_with("--"));
    let mut out: Vec<(String, String)> = custom.map(|(name, text)| (name.clone(), substitute_vars(text, &|var| ctx.custom_property(node, var)))).collect();
    for (name, value) in keyframe_values(props) {
        let mut frame = TrackFrame { offset: 0.0, value, easing: Easing::Linear };
        resolve_vars(&mut frame, &name, Some(node), ctx);
        let text = frame_value(&frame).and_then(|p| ctx.computed(node, p).or_else(|| p.value_to_css_string(Default::default()).ok()));
        out.extend(text.map(|t| (name, t)));
    }
    out
}

/// `frames` with the `var()`s of their easings read on `node`.
pub(crate) fn with_easings_of(frames: &[KeyframeInput], node: NodeId, ctx: &dyn SampleContext) -> Vec<KeyframeInput> {
    let read = |easing: &String| substitute_vars(easing, &|var| ctx.custom_property(node, var));
    frames.iter().map(|k| KeyframeInput { easing: k.easing.as_ref().map(read), ..k.clone() }).collect()
}

/// One declaration of a longhand as a typed property; the failure is recorded.
fn parse_longhand(prop: &str, text: &str) -> Option<P<'static>> {
    match parse_declaration(prop, text) {
        Ok(mut list) if list.len() == 1 => list.pop(),
        Ok(_) => {
            ve_dom::diag::unsupported(prop, text, "not one longhand");
            None
        }
        Err(reason) => {
            ve_dom::diag::unsupported(prop, text, &reason);
            None
        }
    }
}

/// Substitutes the `var()`s of a frame and parses the result again only when the text changed.
/// The value of one track at `progress`; `None` when a keyframe value does not parse.
fn sample_track(track: &Track, underlying: Option<&str>, default_easing: &Easing, progress: f64, current: &dyn Fn() -> Option<RGBA>) -> Option<P<'static>> {
    static LINEAR: Easing = Easing::Linear;
    let first_offset = track.frames[0].offset;
    let last_offset = track.frames[track.frames.len() - 1].offset;
    let mut base = None;
    if let Some(text) = underlying {
        base = Some(parse_longhand(&track.prop, text)?);
    }
    let mut pts: Vec<(f64, &P<'static>, &Easing)> = Vec::with_capacity(track.frames.len() + 2);
    let mut complete = true;
    if first_offset > 0.0 {
        match base.as_ref().or_else(|| frame_value(&track.frames[0])) {
            Some(v) => pts.push((0.0, v, default_easing)),
            None => complete = false,
        }
    }
    for f in &track.frames {
        match frame_value(f) {
            Some(v) => pts.push((f.offset, v, &f.easing)),
            None => complete = false,
        }
    }
    if last_offset < 1.0 && complete {
        match base.as_ref().or_else(|| pts.last().map(|p| p.1)) {
            Some(v) => pts.push((1.0, v, &LINEAR)),
            None => complete = false,
        }
    }
    complete.then(|| sample_points(&pts, progress, current))
}

/// Whether the value changed.
fn resolve_vars(f: &mut TrackFrame, prop: &str, target: Option<NodeId>, ctx: &dyn SampleContext) -> bool {
    let FrameValue::Var { text, last } = &mut f.value else { return false };
    let resolved = match target {
        _ if is_wide(text) => wide_value(text, prop, target, ctx),
        Some(node) => substitute_vars(text, &|name| ctx.custom_property(node, name)),
        None => text.clone(),
    };
    if last.as_ref().is_some_and(|(seen, _)| *seen == resolved) {
        return false;
    }
    let value = parse_longhand(prop, &resolved);
    *last = Some((resolved, value));
    true
}

fn is_wide(text: &str) -> bool {
    matches!(text.trim().to_ascii_lowercase().as_str(), "inherit" | "initial" | "unset")
}

/// The value `keyword` stands for on `target`: its parent's, or the initial one.
fn wide_value(keyword: &str, prop: &str, target: Option<NodeId>, ctx: &dyn SampleContext) -> String {
    let Some(longhand) = Longhand::from_name(prop) else { return keyword.to_string() };
    let inherits = keyword == "inherit" || (keyword == "unset" && longhand.inherited());
    let parent = if inherits { target.and_then(|n| ctx.parent(n)) } else { None };
    parent.and_then(|p| ctx.underlying(p, prop)).unwrap_or_else(|| ComputedStyle::default().longhand_text(longhand))
}

/// The value of a frame; `resolve_vars` ran on it in this sample.
fn frame_value(f: &TrackFrame) -> Option<&P<'static>> {
    match &f.value {
        FrameValue::Parsed(p) => Some(p),
        FrameValue::Var { last, .. } => last.as_ref().and_then(|(_, v)| v.as_ref()),
    }
}

fn sample_points(pts: &[(f64, &P<'static>, &Easing)], p: f64, current: &dyn Fn() -> Option<RGBA>) -> P<'static> {
    match spot(pts, p) {
        Spot::At(i) => pts[i].1.clone(),
        Spot::Between(i, j, t) => interpolate(pts[i].1, pts[j].1, t, current),
    }
}

/// Where a progress falls among keyframes: on one of them, or between two at an eased fraction.
pub(crate) enum Spot {
    At(usize),
    Between(usize, usize, f64),
}

pub(crate) fn spot<V>(pts: &[(f64, V, &Easing)], p: f64) -> Spot {
    let n = pts.len();
    if n == 1 {
        return Spot::At(0);
    }
    let (start, stop) = match pts.iter().position(|k| k.0 > p).unwrap_or(n) {
        0 => (0, 1),
        e if e == n => (n - 2, n - 1),
        e => (e - 1, e),
    };
    let span = pts[stop].0 - pts[start].0;
    if span <= 0.0 {
        return Spot::At(if p < pts[start].0 { start } else { stop });
    }
    Spot::Between(start, stop, pts[start].2.apply((p - pts[start].0) / span))
}

/// Replaces `var(--name[, fallback])` with the custom property value.
pub fn substitute_vars(text: &str, lookup: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    let mut guard = 0;
    while let Some(pos) = rest.find("var(") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 4..];
        let mut depth = 1;
        let mut end = None;
        for (i, c) in after.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            out.push_str(&rest[pos..]);
            return out;
        };
        let inner = &after[..end];
        let parts = split_top(inner, ',');
        let name = parts[0].trim();
        let fallback = if parts.len() > 1 { Some(inner[inner.find(',').unwrap() + 1..].trim().to_string()) } else { None };
        match lookup(name).or(fallback) {
            Some(v) if guard < 32 => {
                guard += 1;
                out.push_str(&substitute_vars(&v, lookup));
            }
            _ => {}
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// A script that computes `NaN` or `Infinity` gives a keyframe value the CSS parser rejects, so the property drops out of that keyframe.
fn is_invalid_number(v: &str) -> bool {
    matches!(v.trim(), "NaN" | "Infinity" | "-Infinity" | "undefined" | "null")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timing::FillMode;

    fn kf(offset: Option<f64>, props: &[(&str, &str)]) -> KeyframeInput {
        KeyframeInput { offset, props: props.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), ..Default::default() }
    }

    #[test]
    fn offsets_are_distributed() {
        let k = normalize_keyframes(
            &[kf(None, &[("a", "1")]), kf(None, &[("a", "2")]), kf(Some(0.8), &[("a", "3")]), kf(None, &[("a", "4")]), kf(None, &[("a", "5")])],
            &Easing::Linear,
        )
        .unwrap();
        let o: Vec<f64> = k.iter().map(|k| k.computed_offset).collect();
        assert_eq!(o[0], 0.0);
        assert!((o[1] - 0.4).abs() < 1e-12);
        assert_eq!(o[2], 0.8);
        assert!((o[3] - 0.9).abs() < 1e-12);
        assert_eq!(o[4], 1.0);
    }

    #[test]
    fn bad_offsets_are_errors() {
        assert!(normalize_keyframes(&[kf(Some(0.5), &[]), kf(Some(0.2), &[])], &Easing::Linear).is_err());
        assert!(normalize_keyframes(&[kf(Some(1.5), &[])], &Easing::Linear).is_err());
        assert!(normalize_keyframes(&[KeyframeInput { easing: Some("wat".into()), ..Default::default() }], &Easing::Linear).is_err());
    }

    #[test]
    fn single_keyframe_is_the_end_and_start_is_underlying() {
        struct Base;
        impl SampleContext for Base {
            fn custom_property(&self, _: NodeId, _: &str) -> Option<String> {
                None
            }
            fn underlying(&self, _: NodeId, p: &str) -> Option<String> {
                (p == "opacity").then(|| "0.2".to_string())
            }
        }
        let mut e =
            Effect::new(Some(NodeId(3)), &[kf(None, &[("opacity", "1")])], Timing { fill: FillMode::Both, ..Timing::default() }, Easing::Linear).unwrap();
        let mut out = Vec::new();
        e.sample(0.5, &Base, &mut out);
        assert_eq!(out[0].1.css(), "0.6");
        out.clear();
        e.sample(0.5, &NoContext, &mut out);
        assert_eq!(out[0].1.css(), "1");
    }

    #[test]
    fn keyframe_easing_applies_per_interval_and_overshoot_extrapolates() {
        let a = KeyframeInput { easing: Some("steps(2, end)".into()), ..kf(Some(0.0), &[("opacity", "0")]) };
        let mut e = Effect::new(None, &[a, kf(Some(1.0), &[("opacity", "1")])], Timing::default(), Easing::Linear).unwrap();
        let mut out = Vec::new();
        e.sample(0.6, &NoContext, &mut out);
        assert_eq!(out[0].1.css(), "0.5");
        let mut e = Effect::new(None, &[kf(Some(0.0), &[("opacity", "0")]), kf(Some(1.0), &[("opacity", "1")])], Timing::default(), Easing::Linear).unwrap();
        out.clear();
        e.sample(1.5, &NoContext, &mut out);
        assert_eq!(out[0].1.css(), "1.5");
    }

    #[test]
    fn inherit_and_initial_keyframes_read_the_parent_and_the_initial_value() {
        struct Tree;
        impl SampleContext for Tree {
            fn custom_property(&self, _: NodeId, _: &str) -> Option<String> {
                None
            }
            fn underlying(&self, n: NodeId, _: &str) -> Option<String> {
                (n == NodeId(1)).then(|| "rgb(200, 0, 0)".to_string())
            }
            fn parent(&self, _: NodeId) -> Option<NodeId> {
                Some(NodeId(1))
            }
        }
        for (from, to, want) in [("inherit", "rgb(0, 0, 200)", "#c80000"), ("initial", "rgb(0, 0, 200)", "#000")] {
            let frames = [kf(Some(0.0), &[("color", from)]), kf(Some(1.0), &[("color", to)])];
            let mut e = Effect::new(Some(NodeId(3)), &frames, Timing { fill: FillMode::Both, ..Timing::default() }, Easing::Linear).unwrap();
            let mut out = Vec::new();
            e.sample(0.0, &Tree, &mut out);
            assert_eq!(out[0].1.css(), want);
        }
    }

    #[test]
    fn var_in_values_resolves_through_context() {
        struct Vars;
        impl SampleContext for Vars {
            fn custom_property(&self, _: NodeId, n: &str) -> Option<String> {
                (n == "--vw").then(|| "1920px".to_string())
            }
            fn underlying(&self, _: NodeId, _: &str) -> Option<String> {
                None
            }
        }
        let mut e = Effect::new(
            Some(NodeId(1)),
            &[kf(Some(0.0), &[("translate", "0 0")]), kf(Some(1.0), &[("translate", "calc(var(--vw) * 0.05) 0")])],
            Timing::default(),
            Easing::Linear,
        )
        .unwrap();
        let mut out = Vec::new();
        e.sample(0.5, &Vars, &mut out);
        assert_eq!(out[0].1.css(), "48px");
    }

    #[test]
    fn a_repeated_progress_still_follows_its_vars_and_current_color() {
        struct Page(&'static str, &'static str);
        impl SampleContext for Page {
            fn custom_property(&self, _: NodeId, n: &str) -> Option<String> {
                (n == "--vw").then(|| self.0.to_string())
            }
            fn underlying(&self, _: NodeId, p: &str) -> Option<String> {
                (p == "color").then(|| self.1.to_string())
            }
        }
        let frames = [
            kf(Some(0.0), &[("translate", "0 0"), ("color", "currentcolor")]),
            kf(Some(1.0), &[("translate", "calc(var(--vw) * 0.05) 0"), ("color", "rgb(0, 0, 0)")]),
        ];
        let mut e = Effect::new(Some(NodeId(1)), &frames, Timing::default(), Easing::Linear).unwrap();
        let mut sample = |page: &Page| {
            let mut out = Vec::new();
            e.sample(0.5, page, &mut out);
            out.iter().map(|(p, v)| format!("{p}: {}", v.css())).collect::<Vec<_>>()
        };
        let first = sample(&Page("1920px", "rgb(200, 100, 0)"));
        assert_eq!(first, sample(&Page("1920px", "rgb(200, 100, 0)")));
        assert_eq!(sample(&Page("1000px", "rgb(200, 100, 0)"))[0], "translate: 25px");
        assert_ne!(sample(&Page("1000px", "rgb(0, 100, 200)"))[1], first[1]);
    }

    #[test]
    fn substitute_handles_fallbacks_and_nesting() {
        let f = |n: &str| (n == "--a").then(|| "10px".to_string());
        assert_eq!(substitute_vars("calc(var(--a) + var(--b, 2px))", &f), "calc(10px + 2px)");
        assert_eq!(substitute_vars("var(--b)", &f), "");
    }
}
