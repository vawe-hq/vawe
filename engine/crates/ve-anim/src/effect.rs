//! A keyframe effect: normalised keyframes (offsets, easing), per-property tracks, and sampling at a progress.

use crate::easing::Easing;
use crate::timing::Timing;
use crate::value::{AnimValue, camel_to_kebab, interpolate, parse_value, split_top};
use std::collections::BTreeSet;
use ve_dom::NodeId;

/// What the effect needs from the style system while it samples.
pub trait SampleContext {
    /// The computed value of custom property `name` on `node` (for `var()` in keyframe values).
    fn custom_property(&self, node: NodeId, name: &str) -> Option<String>;
    /// The value of `prop` on `node` without animations: the implicit 0% and 100% keyframe of a track that lacks them.
    fn underlying(&self, node: NodeId, prop: &str) -> Option<String>;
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
#[derive(Clone, Debug, Default)]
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

#[derive(Clone, Debug)]
struct TrackFrame {
    offset: f64,
    text: String,
    easing: Easing,
    parsed: Option<AnimValue>,
}

#[derive(Clone, Debug)]
struct Track {
    prop: String,
    frames: Vec<TrackFrame>,
}

#[derive(Clone, Debug)]
pub struct Effect {
    pub target: Option<NodeId>,
    pub timing: Timing,
    pub composite: String,
    keyframes: Vec<Keyframe>,
    tracks: Vec<Track>,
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
                None => (default_easing.clone(), "linear".to_string()),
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
        let mut effect = Effect { target, timing, composite: "replace".into(), keyframes: vec![], tracks: vec![], default_easing };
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
        for k in &keyframes {
            for (p, _) in &k.props {
                if !names.contains(p) && p != "offset" && p != "easing" && p != "composite" {
                    names.push(p.clone());
                }
            }
        }
        self.tracks = names
            .into_iter()
            .map(|prop| {
                let frames = keyframes
                    .iter()
                    .filter_map(|k| {
                        k.props.iter().rev().find(|(p, _)| *p == prop).map(|(_, v)| TrackFrame { offset: k.computed_offset, text: v.clone(), easing: k.easing.clone(), parsed: None })
                    })
                    .collect();
                Track { prop, frames }
            })
            .collect();
        self.keyframes = keyframes;
    }

    pub fn keyframes(&self) -> &[Keyframe] {
        &self.keyframes
    }

    pub fn properties(&self) -> Vec<&str> {
        let set: BTreeSet<&str> = self.tracks.iter().map(|t| t.prop.as_str()).collect();
        set.into_iter().collect()
    }

    /// Values of every track at `progress` (the transformed progress of the timing model).
    pub fn sample(&mut self, progress: f64, ctx: &dyn SampleContext, out: &mut Vec<(String, AnimValue)>) {
        let target = self.target;
        let default_easing = self.default_easing.clone();
        for track in &mut self.tracks {
            if track.frames.is_empty() {
                continue;
            }
            let prop = track.prop.clone();
            let resolve = |text: &str| -> String {
                match target {
                    Some(node) if text.contains("var(") => substitute_vars(text, &|name| ctx.custom_property(node, name)),
                    _ => text.to_string(),
                }
            };
            let value_of = |f: &mut TrackFrame| -> AnimValue {
                if f.text.contains("var(") {
                    return parse_value(&prop, &resolve(&f.text));
                }
                f.parsed.get_or_insert_with(|| parse_value(&prop, &f.text)).clone()
            };
            let mut pts: Vec<(f64, AnimValue, Easing)> = Vec::with_capacity(track.frames.len() + 2);
            let first_offset = track.frames[0].offset;
            let last_offset = track.frames[track.frames.len() - 1].offset;
            let base = if first_offset > 0.0 || last_offset < 1.0 { target.and_then(|n| ctx.underlying(n, &prop)).map(|t| parse_value(&prop, &t)) } else { None };
            if first_offset > 0.0 {
                let v = match &base {
                    Some(b) => b.clone(),
                    None => value_of(&mut track.frames[0]),
                };
                pts.push((0.0, v, default_easing.clone()));
            }
            for f in track.frames.iter_mut() {
                let v = value_of(f);
                pts.push((f.offset, v, f.easing.clone()));
            }
            if last_offset < 1.0 {
                let v = match &base {
                    Some(b) => b.clone(),
                    None => pts.last().unwrap().1.clone(),
                };
                pts.push((1.0, v, Easing::Linear));
            }
            out.push((prop.clone(), sample_points(&prop, &pts, progress)));
        }
    }
}

fn sample_points(prop: &str, pts: &[(f64, AnimValue, Easing)], p: f64) -> AnimValue {
    if pts.len() == 1 {
        return pts[0].1.clone();
    }
    let n = pts.len();
    let end = pts.iter().position(|k| k.0 > p).unwrap_or(n);
    let (si, ei) = match end {
        0 => (0, 1),
        e if e == n => (n - 2, n - 1),
        e => (e - 1, e),
    };
    let (start, stop) = (&pts[si], &pts[ei]);
    let span = stop.0 - start.0;
    if span <= 0.0 {
        return if p < start.0 { start.1.clone() } else { stop.1.clone() };
    }
    let local = (p - start.0) / span;
    let eased = start.2.apply(local);
    interpolate(prop, &start.1, &stop.1, eased)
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
        let k = normalize_keyframes(&[kf(None, &[("a", "1")]), kf(None, &[("a", "2")]), kf(Some(0.8), &[("a", "3")]), kf(None, &[("a", "4")]), kf(None, &[("a", "5")])], &Easing::Linear).unwrap();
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
        let mut e = Effect::new(Some(NodeId(3)), &[kf(None, &[("opacity", "1")])], Timing { fill: FillMode::Both, ..Timing::default() }, Easing::Linear).unwrap();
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
        let mut e = Effect::new(Some(NodeId(1)), &[kf(Some(0.0), &[("translate", "0 0")]), kf(Some(1.0), &[("translate", "calc(var(--vw) * 0.05) 0")])], Timing::default(), Easing::Linear).unwrap();
        let mut out = Vec::new();
        e.sample(0.5, &Vars, &mut out);
        assert_eq!(out[0].1.css(), "48px 0px");
    }

    #[test]
    fn substitute_handles_fallbacks_and_nesting() {
        let f = |n: &str| (n == "--a").then(|| "10px".to_string());
        assert_eq!(substitute_vars("calc(var(--a) + var(--b, 2px))", &f), "calc(10px + 2px)");
        assert_eq!(substitute_vars("var(--b)", &f), "");
    }
}
