//! deno_core ops: the thin Rust half of the DOM, style, animation and font APIs that `js/*.js` builds on.

use crate::host::FontFaceDecl;
use crate::state::PageState;
use deno_core::serde_json::{Value, json};
use deno_core::{OpState, op2};
use deno_error::JsErrorBox;
use std::path::PathBuf;
use ve_anim::{AnimationId, AnimationSource, Direction, Easing, Effect, FillMode, Keyframe, KeyframeInput, PlayState, Timing};
use ve_dom::{Document, Namespace, NodeId, NodeKind};
use ve_style::inline;

fn ps(state: &mut OpState) -> &mut PageState {
    state.borrow_mut::<PageState>()
}

fn node(id: u32) -> NodeId {
    NodeId(id)
}

fn valid(doc: &Document, id: u32) -> bool {
    (id as usize) < doc.len()
}

// ---- nodes ----------------------------------------------------------------------------------------------------------

/// `[kind, tag, namespace]`: kind 9 document, 1 element, 3 text, 8 comment; namespace 0 html, 1 svg, 2 other.
#[op2]
#[string]
fn op_ve_node_meta(state: &mut OpState, id: u32) -> String {
    (|| -> Value {
        let doc = &ps(state).document;
        if !valid(doc, id) {
            return json!([0, "", 0]);
        }
        match &doc.node(node(id)).kind {
            NodeKind::Document => json!([9, "", 0]),
            NodeKind::Element(e) => json!([
                1,
                e.tag,
                match e.namespace {
                    Namespace::Html => 0,
                    Namespace::Svg => 1,
                    _ => 2,
                }
            ]),
            NodeKind::Text(_) => json!([3, "#text", 0]),
            NodeKind::Comment(_) => json!([8, "#comment", 0]),
        }
    })()
    .to_string()
}

#[op2(fast)]
fn op_ve_parent(state: &mut OpState, id: u32) -> i32 {
    ps(state).document.parent(node(id)).map_or(-1, |p| p.0 as i32)
}

#[op2]
#[serde]
fn op_ve_children(state: &mut OpState, id: u32) -> Vec<u32> {
    ps(state).document.children(node(id)).iter().map(|c| c.0).collect()
}

#[op2]
#[serde]
fn op_ve_root(state: &mut OpState, document: u32) -> Vec<i32> {
    let d = &ps(state).document;
    let at = |n: Option<NodeId>| n.map_or(-1, |n| n.0 as i32);
    let document = node(document);
    vec![document.0 as i32, at(d.document_element_of(document)), at(d.head_of(document)), at(d.body_of(document))]
}

#[op2(fast)]
fn op_ve_is_connected(state: &mut OpState, id: u32) -> bool {
    let d = &ps(state).document;
    let top = std::iter::successors(Some(node(id)), |&n| d.parent(n)).last();
    top.is_some_and(|t| matches!(d.node(t).kind, NodeKind::Document))
}

#[op2(fast)]
fn op_ve_owner_document(state: &mut OpState, id: u32) -> u32 {
    ps(state).document.owner_document(node(id)).0
}

/// The document node of an `<iframe>`, or -1 while it is not in the page.
#[op2(fast)]
fn op_ve_frame_document(state: &mut OpState, iframe: u32) -> Result<i32, JsErrorBox> {
    match ps(state).frame_document(node(iframe)) {
        Ok(f) => Ok(f.map_or(-1, |f| f.0 as i32)),
        Err(e) => Err(JsErrorBox::generic(e)),
    }
}

#[op2(fast)]
fn op_ve_unsupported(#[string] property: String, #[string] value: String, #[string] reason: String) {
    ve_dom::diag::unsupported(&property, &value, &reason);
}

#[op2(fast)]
fn op_ve_create_element(state: &mut OpState, #[string] ns: String, #[string] tag: String) -> u32 {
    let d = &mut ps(state).document;
    if ns.is_empty() || ns.ends_with("/xhtml") {
        d.create_element(&tag).0
    } else if ns.ends_with("/svg") {
        d.create_element_ns(&tag, Namespace::Svg).0
    } else {
        d.create_element_ns(&tag, Namespace::Other).0
    }
}

#[op2(fast)]
fn op_ve_create_text(state: &mut OpState, #[string] text: String, comment: bool) -> u32 {
    let d = &mut ps(state).document;
    if comment { d.create_comment(&text).0 } else { d.create_text(&text).0 }
}

#[op2(fast)]
fn op_ve_append(state: &mut OpState, parent: u32, child: u32) {
    let d = &mut ps(state).document;
    if valid(d, parent) && valid(d, child) && !is_ancestor(d, node(child), node(parent)) {
        d.append_child(node(parent), node(child));
    }
}

fn is_ancestor(d: &Document, maybe_ancestor: NodeId, of: NodeId) -> bool {
    let mut cur = Some(of);
    while let Some(c) = cur {
        if c == maybe_ancestor {
            return true;
        }
        cur = d.parent(c);
    }
    false
}

#[op2(fast)]
fn op_ve_insert_before(state: &mut OpState, parent: u32, child: u32, reference: i32) {
    let d = &mut ps(state).document;
    if valid(d, parent) && valid(d, child) && !is_ancestor(d, node(child), node(parent)) {
        d.insert_before(node(parent), node(child), (reference >= 0).then(|| node(reference as u32)));
    }
}

#[op2(fast)]
fn op_ve_remove(state: &mut OpState, child: u32) {
    ps(state).document.remove_child(node(child));
}

#[op2]
#[string]
fn op_ve_text_content(state: &mut OpState, id: u32) -> String {
    let d = &ps(state).document;
    match &d.node(node(id)).kind {
        NodeKind::Text(t) | NodeKind::Comment(t) => t.clone(),
        NodeKind::Document => String::new(),
        NodeKind::Element(_) => d.text_content(node(id)),
    }
}

#[op2(fast)]
fn op_ve_set_text_content(state: &mut OpState, id: u32, #[string] text: String) {
    let d = &mut ps(state).document;
    match d.node(node(id)).kind {
        NodeKind::Text(_) | NodeKind::Comment(_) => d.set_comment_or_text(node(id), &text),
        _ => d.set_text_content(node(id), &text),
    }
}

/// The DOM standard lowercases attribute names on html elements only: `viewBox` and `stdDeviation` keep their case.
fn attr_name(d: &Document, n: NodeId, name: String) -> String {
    if d.element(n).is_some_and(|e| e.namespace == Namespace::Html) { name.to_ascii_lowercase() } else { name }
}

/// One element when the attribute exists, none otherwise.
#[op2]
#[serde]
fn op_ve_attr_get(state: &mut OpState, id: u32, #[string] name: String) -> Vec<String> {
    let d = &ps(state).document;
    d.get_attribute(node(id), &attr_name(d, node(id), name)).map(str::to_string).into_iter().collect()
}

#[op2(fast)]
fn op_ve_attr_set(state: &mut OpState, id: u32, #[string] name: String, #[string] value: String) {
    let d = &mut ps(state).document;
    let name = attr_name(d, node(id), name);
    d.set_attribute(node(id), &name, &value);
}

#[op2(fast)]
fn op_ve_attr_remove(state: &mut OpState, id: u32, #[string] name: String) {
    let d = &mut ps(state).document;
    let name = attr_name(d, node(id), name);
    d.remove_attribute(node(id), &name);
}

#[op2]
#[serde]
fn op_ve_attr_list(state: &mut OpState, id: u32) -> Vec<(String, String)> {
    ps(state).document.element(node(id)).map_or_else(Vec::new, |e| e.attrs.iter().map(|a| (a.name.clone(), a.value.clone())).collect())
}

const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];

fn escape(s: &str, attr: bool) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' if !attr => o.push_str("&lt;"),
            '>' if !attr => o.push_str("&gt;"),
            '"' if attr => o.push_str("&quot;"),
            c => o.push(c),
        }
    }
    o
}

/// `id` and what it holds as HTML text, as `outerHTML` writes it.
pub fn serialize(d: &Document, id: NodeId, out: &mut String) {
    match &d.node(id).kind {
        NodeKind::Text(t) => {
            let raw = d.parent(id).and_then(|p| d.tag(p)).is_some_and(|t| matches!(t, "script" | "style"));
            out.push_str(&if raw { t.clone() } else { escape(t, false) });
        }
        NodeKind::Comment(t) => out.push_str(&format!("<!--{t}-->")),
        NodeKind::Document => d.children(id).iter().for_each(|&c| serialize(d, c, out)),
        NodeKind::Element(e) => {
            out.push('<');
            out.push_str(&e.tag);
            for a in &e.attrs {
                out.push_str(&format!(" {}=\"{}\"", a.name, escape(&a.value, true)));
            }
            out.push('>');
            if e.namespace == Namespace::Html && VOID.contains(&e.tag.as_str()) {
                return;
            }
            d.children(d.template_content(id).unwrap_or(id)).iter().for_each(|&c| serialize(d, c, out));
            out.push_str(&format!("</{}>", e.tag));
        }
    }
}

/// The `content` fragment of a `<template>`, or -1 for any other element.
#[op2(fast)]
fn op_ve_template_content(state: &mut OpState, id: u32) -> i32 {
    ps(state).document.ensure_template_content(node(id)).map_or(-1, |n| n.0 as i32)
}

#[op2]
#[string]
fn op_ve_serialize(state: &mut OpState, id: u32, outer: bool) -> String {
    let d = &ps(state).document;
    let mut out = String::new();
    if outer {
        serialize(d, node(id), &mut out);
    } else {
        let of = d.template_content(node(id)).unwrap_or(node(id));
        d.children(of).iter().for_each(|&c| serialize(d, c, &mut out));
    }
    out
}

#[op2(fast)]
fn op_ve_set_inner_html(state: &mut OpState, id: u32, #[string] html: String) {
    ps(state).document.set_inner_html(node(id), &html);
}

fn clone_subtree(d: &mut Document, id: NodeId, deep: bool) -> NodeId {
    let copy = match d.node(id).kind.clone() {
        NodeKind::Text(t) => d.create_text(&t),
        NodeKind::Comment(t) => d.create_comment(&t),
        NodeKind::Document => d.create_element("div"),
        NodeKind::Element(e) => {
            let n = d.create_element_ns(&e.tag, e.namespace);
            for a in &e.attrs {
                d.set_attribute(n, &a.name, &a.value);
            }
            n
        }
    };
    if deep {
        for c in d.children(id).to_vec() {
            let cc = clone_subtree(d, c, true);
            d.append_child(copy, cc);
        }
        if let Some((from, to)) = d.template_content(id).zip(d.ensure_template_content(copy)) {
            for c in d.children(from).to_vec() {
                let cc = clone_subtree(d, c, true);
                d.append_child(to, cc);
            }
        }
    }
    copy
}

#[op2(fast)]
fn op_ve_clone(state: &mut OpState, id: u32, deep: bool) -> u32 {
    clone_subtree(&mut ps(state).document, node(id), deep).0
}

#[op2]
#[serde]
fn op_ve_query_all(state: &mut OpState, scope: u32, #[string] selector: String) -> Result<Vec<u32>, JsErrorBox> {
    let PageState { document, host, .. } = ps(state);
    host.query_selector_all(document, node(scope), &selector)
        .map(|v| v.into_iter().map(|n| n.0).collect())
        .map_err(|e| JsErrorBox::generic(format!("SyntaxError: {e}")))
}

#[op2(fast)]
fn op_ve_matches(state: &mut OpState, id: u32, #[string] selector: String) -> Result<bool, JsErrorBox> {
    let PageState { document, host, .. } = ps(state);
    host.matches(document, node(id), &selector).map_err(|e| JsErrorBox::generic(format!("SyntaxError: {e}")))
}

#[op2(fast)]
fn op_ve_by_id(state: &mut OpState, #[string] id: String) -> i32 {
    ps(state).document.get_element_by_id(&id).map_or(-1, |n| n.0 as i32)
}

// ---- inline style ---------------------------------------------------------------------------------------------------

#[op2]
#[string]
fn op_ve_style_get(state: &mut OpState, id: u32, #[string] name: String) -> String {
    inline::get_property(&ps(state).document, node(id), &name)
}

#[op2]
#[string]
fn op_ve_style_priority(state: &mut OpState, id: u32, #[string] name: String) -> String {
    if inline::get_priority(&ps(state).document, node(id), &name) { "important".into() } else { String::new() }
}

#[op2(fast)]
fn op_ve_style_set(state: &mut OpState, id: u32, #[string] name: String, #[string] value: String, important: bool) {
    let value = if important && !value.trim().is_empty() { format!("{} !important", value.trim()) } else { value };
    inline::set_property(&mut ps(state).document, node(id), &name, &value);
}

#[op2]
#[serde]
fn op_ve_style_names(state: &mut OpState, id: u32) -> Vec<String> {
    inline::property_names(&ps(state).document, node(id))
}

#[op2]
#[string]
fn op_ve_style_text(state: &mut OpState, id: u32) -> String {
    inline::css_text(&ps(state).document, node(id))
}

// ---- computed style, layout -----------------------------------------------------------------------------------------

/// The node of `::before` (`after`: `::after`), 0 when the page makes none.
#[op2(fast)]
fn op_ve_pseudo(state: &mut OpState, id: u32, after: bool) -> u32 {
    ps(state).prepare_styles();
    ps(state).document.pseudos(node(id)).map_or(0, |p| p[usize::from(after)].0)
}

#[op2]
#[string]
fn op_ve_computed_get(state: &mut OpState, id: u32, #[string] name: String) -> String {
    let key = if name.starts_with("--") { name } else { name.to_ascii_lowercase() };
    ps(state).sync_animations();
    let PageState { document, host, .. } = ps(state);
    let computed = host.computed_property(document, node(id), &key);
    if matches!(key.as_str(), "width" | "height") && document.element(node(id)).is_some() && !computed.as_deref().is_some_and(|v| v.ends_with("px")) {
        let r = host.bounding_rect(document, node(id));
        return format!("{}px", if key == "width" { r.width } else { r.height });
    }
    computed.unwrap_or_else(String::new)
}

#[op2]
#[serde]
fn op_ve_client_rect(state: &mut OpState, id: u32) -> Vec<f64> {
    ps(state).sync_animations();
    let PageState { document, host, .. } = ps(state);
    let r = host.client_rect(document, node(id));
    vec![r.x, r.y, r.width, r.height]
}

#[op2]
#[serde]
fn op_ve_client_quad(state: &mut OpState, id: u32) -> Vec<f64> {
    ps(state).sync_animations();
    let PageState { document, host, .. } = ps(state);
    host.client_quad(document, node(id))
}

#[op2]
#[serde]
fn op_ve_scroll_size(state: &mut OpState, id: u32) -> (f64, f64) {
    ps(state).sync_animations();
    let PageState { document, host, .. } = ps(state);
    host.scroll_size(document, node(id))
}

#[op2]
#[serde]
fn op_ve_text_rects(state: &mut OpState, id: u32, from: u32, to: u32) -> Vec<f64> {
    ps(state).sync_animations();
    let PageState { document, host, .. } = ps(state);
    host.text_rects(document, node(id), (from as usize, to as usize)).iter().flat_map(|r| [r.x, r.y, r.width, r.height]).collect()
}

/// `null` when the host lays nothing out, else the loaded `@font-face` families after the pending loads (or `family`) finish.
#[op2]
#[serde]
fn op_ve_fonts_settle(state: &mut OpState, #[string] family: String) -> Option<Vec<String>> {
    let PageState { document, host, .. } = ps(state);
    host.settle_fonts(document, (!family.is_empty()).then_some(family.as_str()))
}

/// The document's version as a float: it changes whenever what the documents show changes.
#[op2(fast)]
fn op_ve_document_version(state: &mut OpState) -> f64 {
    ps(state).document.version() as f64
}

#[op2]
#[serde]
fn op_ve_computed_names(state: &mut OpState, id: u32) -> Vec<String> {
    ps(state).sync_css_animations();
    let PageState { document, host, .. } = ps(state);
    host.computed_names(document, node(id))
}

#[op2]
#[serde]
fn op_ve_rect(state: &mut OpState, id: u32) -> Vec<f64> {
    ps(state).sync_animations();
    let PageState { document, host, .. } = ps(state);
    let r = host.bounding_rect(document, node(id));
    vec![r.x, r.y, r.width, r.height]
}

// ---- animations -----------------------------------------------------------------------------------------------------

fn num(v: &Value, default: f64) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(default),
        Value::String(s) => match s.as_str() {
            "Infinity" | "inf" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            "NaN" => f64::NAN,
            other => other.parse().unwrap_or(default),
        },
        _ => default,
    }
}

fn parse_timing(v: &Value) -> Result<Timing, JsErrorBox> {
    let mut t = Timing::default();
    let get = |k: &str| v.get(k).filter(|x| !x.is_null());
    if let Some(x) = get("delay") {
        t.delay_ms = num(x, 0.0);
    }
    if let Some(x) = get("endDelay") {
        t.end_delay_ms = num(x, 0.0);
    }
    if let Some(x) = get("iterationStart") {
        t.iteration_start = num(x, 0.0);
    }
    if let Some(x) = get("iterations") {
        t.iterations = num(x, 1.0);
    }
    match get("duration") {
        Some(Value::String(s)) if s == "auto" => {}
        Some(x) => {
            t.duration_ms = num(x, 0.0);
            t.duration_auto = false;
        }
        None => {}
    }
    if let Some(Value::String(s)) = get("fill") {
        t.fill = FillMode::parse(s).ok_or_else(|| JsErrorBox::type_error(format!("invalid fill: {s}")))?;
    }
    if let Some(Value::String(s)) = get("direction") {
        t.direction = Direction::parse(s).ok_or_else(|| JsErrorBox::type_error(format!("invalid direction: {s}")))?;
    }
    if let Some(Value::String(s)) = get("easing") {
        t.easing = Easing::parse(s).ok_or_else(|| JsErrorBox::type_error(format!("invalid easing: {s}")))?;
    }
    t.validate().map_err(JsErrorBox::type_error)?;
    Ok(t)
}

fn parse_keyframes(v: &Value) -> Vec<KeyframeInput> {
    v.as_array().map_or_else(Vec::new, |a| {
        a.iter()
            .map(|k| KeyframeInput {
                offset: k.get("offset").filter(|x| !x.is_null()).map(|x| num(x, f64::NAN)),
                easing: k.get("easing").and_then(Value::as_str).map(str::to_string),
                composite: k.get("composite").and_then(Value::as_str).map(str::to_string),
                props: k
                    .get("props")
                    .and_then(Value::as_array)
                    .map(|p| p.iter().filter_map(|kv| Some((kv.get(0)?.as_str()?.to_string(), kv.get(1)?.as_str()?.to_string()))).collect())
                    .unwrap_or_else(Vec::new),
            })
            .collect()
    })
}

fn parse_json(s: &str) -> Result<Value, JsErrorBox> {
    deno_core::serde_json::from_str(s).map_err(|e| JsErrorBox::type_error(format!("bad json: {e}")))
}

#[op2(fast)]
fn op_ve_anim_create(state: &mut OpState, target: i32, #[string] keyframes: String, #[string] timing: String, play: bool) -> Result<u32, JsErrorBox> {
    let frames = parse_keyframes(&parse_json(&keyframes)?);
    let timing = parse_timing(&parse_json(&timing)?)?;
    let target = (target >= 0).then(|| node(target as u32));
    let effect = Effect::new(target, &frames, timing, Easing::Linear).map_err(JsErrorBox::type_error)?;
    let tl = &mut ps(state).timeline;
    let id = if play { tl.animate(effect) } else { tl.add(effect, AnimationSource::Waapi) };
    Ok(id.0)
}

fn opt(v: Option<f64>) -> Value {
    match v {
        Some(x) if x.is_finite() => json!(x),
        Some(x) if x > 0.0 => json!("Infinity"),
        Some(_) => json!("-Infinity"),
        None => Value::Null,
    }
}

/// `[currentTime, startTime, playbackRate, playState, target, kind, cssName]`.
#[op2]
#[string]
fn op_ve_anim_info(state: &mut OpState, id: u32) -> String {
    (|| -> Value {
        let tl = &ps(state).timeline;
        let a = AnimationId(id);
        let Some(anim) = tl.get(a) else { return Value::Null };
        let (kind, name) = match &anim.source {
            AnimationSource::Waapi => (0, String::new()),
            AnimationSource::Css { name, .. } => (1, name.clone()),
        };
        json!([
            opt(tl.current_time_of(a)),
            opt(tl.start_time_of(a)),
            tl.playback_rate_of(a),
            tl.play_state(a).name(),
            anim.effect.target.map_or(-1, |n| n.0 as i64),
            kind,
            name
        ])
    })()
    .to_string()
}

/// The play state as an index into `idle running paused finished`, or -1 when there is no such animation.
#[op2(fast)]
fn op_ve_anim_state(state: &mut OpState, id: u32) -> i32 {
    let tl = &ps(state).timeline;
    let a = AnimationId(id);
    if tl.get(a).is_none() {
        return -1;
    }
    match tl.play_state(a) {
        PlayState::Idle => 0,
        PlayState::Running => 1,
        PlayState::Paused => 2,
        PlayState::Finished => 3,
    }
}

#[op2(fast)]
fn op_ve_anim_do(state: &mut OpState, id: u32, #[string] cmd: String, arg: f64, has_arg: bool) -> Result<(), JsErrorBox> {
    let tl = &mut ps(state).timeline;
    let a = AnimationId(id);
    let arg_opt = has_arg.then_some(arg);
    let invalid = |m: String| JsErrorBox::generic(format!("InvalidStateError: {m}"));
    match cmd.as_str() {
        "play" => tl.play(a).map_err(invalid),
        "pause" => tl.pause(a).map_err(invalid),
        "finish" => tl.finish(a).map_err(invalid),
        "cancel" => {
            tl.cancel(a);
            Ok(())
        }
        "reverse" => tl.reverse(a).map_err(invalid),
        "set_current_time" => tl.set_current_time(a, arg_opt).map_err(JsErrorBox::type_error),
        "set_start_time" => {
            tl.set_start_time(a, arg_opt);
            Ok(())
        }
        "set_rate" => {
            tl.set_playback_rate(a, arg);
            Ok(())
        }
        other => Err(JsErrorBox::type_error(format!("unknown animation command {other}"))),
    }
}

#[op2]
#[string]
fn op_ve_anim_computed_timing(state: &mut OpState, id: u32) -> String {
    {
        let tl = &ps(state).timeline;
        let a = AnimationId(id);
        let c = tl.computed_timing(a);
        let t = &tl.get(a).unwrap().effect.timing;
        json!({
            "delay": t.delay_ms, "endDelay": t.end_delay_ms, "fill": if t.fill == FillMode::Auto { "none" } else { t.fill.name() },
            "iterationStart": t.iteration_start, "iterations": opt(Some(t.iterations)), "duration": opt(Some(t.duration_ms)),
            "direction": t.direction.name(), "endTime": opt(Some(c.end_time)), "activeDuration": opt(Some(c.active_duration)),
            "localTime": opt(c.local_time), "progress": opt(c.progress), "currentIteration": opt(c.current_iteration),
        })
    }
    .to_string()
}

#[op2(fast)]
fn op_ve_anim_set_timing(state: &mut OpState, id: u32, #[string] timing: String) -> Result<(), JsErrorBox> {
    let t = parse_timing(&parse_json(&timing)?)?;
    let tl = &mut ps(state).timeline;
    if let Some(e) = tl.effect_mut(AnimationId(id)) {
        e.timing = t;
    }
    Ok(())
}

#[op2(fast)]
fn op_ve_anim_set_keyframes(state: &mut OpState, id: u32, #[string] keyframes: String) -> Result<(), JsErrorBox> {
    let frames = parse_keyframes(&parse_json(&keyframes)?);
    let tl = &mut ps(state).timeline;
    if let Some(e) = tl.effect_mut(AnimationId(id)) {
        e.set_keyframes(&frames).map_err(JsErrorBox::type_error)?;
    }
    Ok(())
}

#[op2]
#[string]
fn op_ve_anim_keyframes(state: &mut OpState, id: u32) -> String {
    let frames = ps(state).keyframes_of(AnimationId(id));
    let shown =
        |k: &Keyframe| json!({"offset": k.offset, "computedOffset": k.computed_offset, "easing": k.easing_text, "composite": k.composite, "props": k.props});
    Value::Array(frames.iter().map(shown).collect()).to_string()
}

#[op2]
#[serde]
fn op_ve_doc_animations(state: &mut OpState) -> Vec<u32> {
    let s = ps(state);
    s.sync_css_animations();
    s.timeline.relevant().into_iter().map(|a| a.0).collect()
}

#[op2]
#[serde]
fn op_ve_node_animations(state: &mut OpState, id: u32) -> Vec<u32> {
    let s = ps(state);
    s.sync_css_animations();
    s.timeline.animations_of(node(id)).into_iter().map(|a| a.0).collect()
}

#[op2(fast)]
fn op_ve_timeline_time(state: &mut OpState) -> f64 {
    ps(state).timeline.current_time()
}

// ---- fonts, files, page info ---------------------------------------------------------------------------------------

#[op2]
#[string]
fn op_ve_font_faces(state: &mut OpState) -> String {
    {
        let PageState { document, host, .. } = ps(state);
        Value::Array(host.font_faces(document).into_iter().map(|f| json!({"family": f.family, "weight": f.weight, "style": f.style, "path": f.path})).collect())
    }
    .to_string()
}

#[op2(fast)]
fn op_ve_font_load(
    state: &mut OpState,
    #[string] family: String,
    #[string] weight: String,
    #[string] style: String,
    #[string] src: String,
) -> Result<(), JsErrorBox> {
    let s = ps(state);
    let path = if src.is_empty() { String::new() } else { resolve_path(&s.env.base_dir, &s.env.root_dir, &src)?.display().to_string() };
    let face = FontFaceDecl { family, weight, style, path };
    s.host.load_font(&face).map_err(JsErrorBox::generic)?;
    if !s.loaded_fonts.contains(&face) {
        s.loaded_fonts.push(face);
    }
    Ok(())
}

/// `url` as a file the page may read (`ve_dom::contain::resolve_page_file`).
pub fn resolve_path(base: &std::path::Path, root: &std::path::Path, url: &str) -> Result<PathBuf, JsErrorBox> {
    let url = url.strip_prefix("file://").unwrap_or(url);
    ve_dom::contain::resolve_page_file(root, base, url).map_err(|e| JsErrorBox::generic(format!("NetworkError: {e}")))
}

fn cssom_json(rules: &[ve_style::CssomRule]) -> Value {
    Value::Array(
        rules
            .iter()
            .map(|r| json!({ "t": r.kind, "text": r.css_text, "p": r.prelude, "d": r.decls.iter().map(|d| json!([d.name, d.value, d.important])).collect::<Vec<_>>(), "r": cssom_json(&r.rules) }))
            .collect(),
    )
}

/// The `<style>` and `<link rel=stylesheet>` sheets in document order, as `document.styleSheets` lists them.
#[op2]
#[string]
fn op_ve_style_sheets(state: &mut OpState) -> String {
    let s = ps(state);
    let d = &s.document;
    let mut out = Vec::new();
    for n in d.descendants(d.root()) {
        let (text, href) = match d.tag(n) {
            Some("style") => (d.sheet_text(n), None),
            Some("link") if d.get_attribute(n, "rel").is_some_and(|r| r.split_ascii_whitespace().any(|w| w.eq_ignore_ascii_case("stylesheet"))) => {
                let Some(href) = d.get_attribute(n, "href") else { continue };
                let Some(text) = resolve_path(&s.env.base_dir, &s.env.root_dir, href).ok().and_then(|p| std::fs::read_to_string(p).ok()) else { continue };
                (text, Some(href.to_string()))
            }
            _ => continue,
        };
        out.push(json!({ "owner": n.0, "href": href, "rules": cssom_json(&ve_style::cssom_rules(&text)) }));
    }
    Value::Array(out).to_string()
}

/// `insertRule` and `deleteRule`: the sheet of `id` is now `rules`. Each must be one rule.
#[op2]
fn op_ve_set_sheet(state: &mut OpState, id: u32, #[serde] rules: Vec<String>) -> Result<(), JsErrorBox> {
    if rules.iter().any(|r| ve_style::cssom_rules(r).len() != 1) {
        return Err(JsErrorBox::generic("SyntaxError: that is not one css rule"));
    }
    ps(state).document.set_sheet_text(node(id), rules.join("\n"));
    Ok(())
}

#[op2]
#[buffer]
fn op_ve_read_file(state: &mut OpState, #[string] url: String) -> Result<Vec<u8>, JsErrorBox> {
    let s = ps(state);
    let path = resolve_path(&s.env.base_dir, &s.env.root_dir, &url)?;
    std::fs::read(path).map_err(|_| JsErrorBox::generic("NetworkError: cannot read file"))
}

#[op2(fast)]
fn op_ve_file_exists(state: &mut OpState, #[string] url: String) -> bool {
    let s = ps(state);
    resolve_path(&s.env.base_dir, &s.env.root_dir, &url).is_ok_and(|p| p.is_file())
}

#[op2]
#[serde]
fn op_ve_image_size(state: &mut OpState, #[string] url: String) -> Vec<u32> {
    let s = ps(state);
    let Ok(path) = resolve_path(&s.env.base_dir, &s.env.root_dir, &url) else { return vec![] };
    let Ok(mut file) = std::fs::File::open(path) else { return vec![] };
    let mut head = vec![0u8; 65536];
    let n = std::io::Read::read(&mut file, &mut head).unwrap_or(0);
    head.truncate(n);
    crate::imagesize::dimensions(&head).map_or_else(Vec::new, |d| d.to_vec())
}

/// `[width, height, duration]` of the video file `url`, or `[]` with the reason in the page problems.
#[op2]
#[serde]
fn op_ve_video_info(state: &mut OpState, #[string] url: String) -> Vec<f64> {
    match ps(state).video_info(&url) {
        Ok(i) => vec![i.width as f64, i.height as f64, i.duration],
        Err(e) => {
            ve_dom::diag::problem(format!("video not readable: {e}"));
            vec![]
        }
    }
}

#[op2(fast)]
fn op_ve_video_seek(state: &mut OpState, id: u32, t: f64) {
    ps(state).video_times.insert(id, t);
}

#[op2]
#[string]
fn op_ve_page_info(state: &mut OpState) -> String {
    {
    let e = &ps(state).env;
    json!({"url": e.page_url, "search": e.search, "width": e.width, "height": e.height, "deviceScale": e.device_scale, "baseDir": e.base_dir.display().to_string()})
}.to_string()
}

#[op2(fast)]
fn op_ve_console(state: &mut OpState, #[string] level: String, #[string] text: String) {
    let s = ps(state);
    if s.console.len() < 20000 {
        s.console.push((level, text));
    }
}

#[op2(fast)]
fn op_ve_report_error(state: &mut OpState, #[string] text: String) {
    ps(state).errors.push(text);
}

#[op2(fast)]
fn op_ve_timeline_seek(state: &mut OpState, t_ms: f64) {
    ps(state).seek_timeline(t_ms);
}

#[op2(fast)]
fn op_ve_eval_result(state: &mut OpState, #[string] text: String) {
    ps(state).eval_result = Some(text);
}

// The op2 macro expands an async op to unwrap_or_default, which the clippy ban forbids.
#[allow(clippy::disallowed_methods)]
mod async_ops {
    use deno_core::op2;

    #[op2]
    pub async fn op_ve_yield() {
        tokio::task::yield_now().await;
    }
}
use async_ops::op_ve_yield;

// ---- canvas 2d ------------------------------------------------------------------------------------------------------

/// The page's text shaping, for the canvas calls that waited until somebody read the pixels.
pub(crate) struct HostText<'a>(pub &'a mut dyn crate::host::PageHost);

impl ve_canvas::TextShaper for HostText<'_> {
    fn shape(&mut self, text: &str, font: &ve_canvas::FontSpec) -> Option<ve_canvas::ShapedText> {
        self.0.shape_text(text, font)
    }
}

struct CanvasEnv<'a> {
    host: &'a mut dyn crate::host::PageHost,
    canvases: &'a mut std::collections::BTreeMap<u32, ve_canvas::DeferredCanvas>,
    kept: &'a std::collections::BTreeMap<u32, ve_canvas::Picture>,
    images: &'a mut std::collections::HashMap<String, Option<std::sync::Arc<ve_canvas::Bitmap>>>,
    base_dir: &'a std::path::Path,
    root_dir: &'a std::path::Path,
}

impl ve_canvas::TextShaper for CanvasEnv<'_> {
    fn shape(&mut self, text: &str, font: &ve_canvas::FontSpec) -> Option<ve_canvas::ShapedText> {
        self.host.shape_text(text, font)
    }
}

impl CanvasEnv<'_> {
    fn bitmap(&mut self, url: &str) -> Option<std::sync::Arc<ve_canvas::Bitmap>> {
        if let Some(hit) = self.images.get(url) {
            return hit.clone();
        }
        let bytes = ve_canvas::data_url_bytes(url).or_else(|| resolve_path(self.base_dir, self.root_dir, url).ok().and_then(|p| std::fs::read(p).ok()));
        let decoded = bytes.and_then(|b| ve_canvas::decode_image(&b)).map(std::sync::Arc::new);
        if decoded.is_none() && !url.is_empty() {
            let name: String = url.chars().take(80).collect();
            ve_dom::diag::problem(format!("drawImage: cannot read the image {name}"));
        }
        self.images.insert(url.to_string(), decoded.clone());
        decoded
    }
}

impl ve_canvas::Page for CanvasEnv<'_> {
    fn picture(&mut self, src: &ve_canvas::ImageRef) -> Option<ve_canvas::Picture> {
        match src {
            ve_canvas::ImageRef::Canvas(id) => self.canvases.get_mut(id).map(ve_canvas::DeferredCanvas::picture),
            ve_canvas::ImageRef::Kept(id) => self.kept.get(id).cloned(),
            ve_canvas::ImageRef::Url(url) => self.bitmap(url).map(ve_canvas::Picture::from_pixels),
        }
    }
}

fn canvas_env(s: &mut PageState) -> CanvasEnv<'_> {
    let PageState { host, canvases, kept_pictures: kept, images, env, .. } = s;
    CanvasEnv { host: &mut **host, canvases, kept, images, base_dir: &env.base_dir, root_dir: &env.root_dir }
}

const HTML_IMAGES_KEPT: usize = 4;

/// Draws an SVG `data:` image that holds HTML in `<foreignObject>` into the image cache. Answers `{"size": [w, h]}`, `{"error": why}`,
/// or `{}` for any other image.
#[op2]
#[string]
fn op_ve_image_prepare(state: &mut OpState, #[string] url: String) -> String {
    let s = ps(state);
    if !url.get(..18).is_some_and(|h| h.eq_ignore_ascii_case("data:image/svg+xml")) {
        return "{}".into();
    }
    if let Some(Some(b)) = s.images.get(&url) {
        return json!({ "size": [b.width(), b.height()] }).to_string();
    }
    let Some(text) = ve_image::data_url::decode(&url).and_then(|b| String::from_utf8(b).ok()) else {
        return json!({ "error": "the SVG image does not decode" }).to_string();
    };
    if !text.contains("foreignObject") {
        return "{}".into();
    }
    match s.host.svg_html_image(&text) {
        Ok(bitmap) => {
            let size = [bitmap.width(), bitmap.height()];
            s.images.insert(url.clone(), Some(std::sync::Arc::new(bitmap)));
            s.html_images.push_back(url);
            while s.html_images.len() > HTML_IMAGES_KEPT {
                if let Some(old) = s.html_images.pop_front() {
                    s.images.remove(&old);
                }
            }
            json!({ "size": size }).to_string()
        }
        Err(e) => json!({ "error": e }).to_string(),
    }
}

/// The decoded image at `url` (a `data:` url or a file of the page), cached per page.
#[cfg_attr(not(feature = "webgl"), allow(dead_code))]
pub(crate) fn load_bitmap(s: &mut PageState, url: &str) -> Option<std::sync::Arc<ve_canvas::Bitmap>> {
    canvas_env(s).bitmap(url)
}

/// Canvas `id`, out of the page while it changes; made at `w` x `h` when no script drew on it yet.
fn canvas_for(s: &mut PageState, id: u32, w: u32, h: u32) -> ve_canvas::DeferredCanvas {
    match s.canvases.remove(&id) {
        Some(c) => c,
        None => ve_canvas::DeferredCanvas::new(id, w.clamp(1, 16384), h.clamp(1, 16384)),
    }
}

/// Gives a batch of recorded commands to canvas `id` (created at `w` x `h` on first use); returns the answer of the last one as json.
#[op2]
#[string]
fn op_ve_canvas_exec(state: &mut OpState, id: u32, w: u32, h: u32, #[string] batch: String) -> String {
    let s = ps(state);
    let Ok(Value::Array(cmds)) = deno_core::serde_json::from_str::<Value>(&batch) else { return "null".into() };
    let mut canvas = canvas_for(s, id, w, h);
    let last = canvas.queue(cmds, &mut canvas_env(s));
    s.canvases.insert(id, canvas);
    last.to_string()
}

#[op2(fast)]
fn op_ve_canvas_reset(state: &mut OpState, id: u32, w: u32, h: u32) {
    let s = ps(state);
    let mut c = canvas_for(s, id, w, h);
    c.reset(w.clamp(1, 16384), h.clamp(1, 16384));
    s.canvases.insert(id, c);
}

/// Keeps the pixels canvas `id` (or the WebGL snapshot at `url`) has now, for a pattern or an `ImageBitmap`; `op_ve_canvas_forget` lets go.
#[op2(fast)]
fn op_ve_canvas_keep(state: &mut OpState, id: u32, w: u32, h: u32, #[string] url: String) -> u32 {
    let s = ps(state);
    let picture = if url.is_empty() {
        let mut c = canvas_for(s, id, w, h);
        let picture = c.picture();
        s.canvases.insert(id, c);
        Some(picture)
    } else {
        canvas_env(s).bitmap(&url).map(ve_canvas::Picture::from_pixels)
    };
    let key = s.kept_pictures.last_key_value().map_or(0, |(k, _)| k + 1);
    if let Some(p) = picture {
        s.kept_pictures.insert(key, p);
    }
    key
}

#[op2(fast)]
fn op_ve_canvas_forget(state: &mut OpState, key: u32) {
    ps(state).kept_pictures.remove(&key);
}

#[op2]
#[buffer]
fn op_ve_canvas_get_image(state: &mut OpState, id: u32, x: i32, y: i32, w: u32, h: u32) -> Vec<u8> {
    let PageState { host, canvases, .. } = ps(state);
    match canvases.get_mut(&id) {
        Some(c) => c.get_image_data(&mut HostText(&mut **host), (x, y), (w, h)),
        None => vec![0; (w as usize) * (h as usize) * 4],
    }
}

#[op2(fast)]
fn op_ve_canvas_put_image(state: &mut OpState, id: u32, cw: u32, ch: u32, #[buffer] data: &[u8], w: u32, h: u32, dx: i32, dy: i32) {
    let s = ps(state);
    if data.len() < (w as usize) * (h as usize) * 4 {
        return;
    }
    let mut c = canvas_for(s, id, cw, ch);
    c.put_image_data(&mut HostText(&mut *s.host), data, (w, h), (dx, dy));
    s.canvases.insert(id, c);
}

#[op2]
#[string]
fn op_ve_canvas_data_url(state: &mut OpState, id: u32, w: u32, h: u32) -> String {
    let s = ps(state);
    let mut c = canvas_for(s, id, w, h);
    let url = ve_canvas::png_data_url(&c.pixels(&mut HostText(&mut *s.host))).unwrap_or_else(|| "data:,".into());
    s.canvases.insert(id, c);
    url
}

deno_core::extension!(
    ve_page,
    ops = [
        op_ve_node_meta,
        op_ve_parent,
        op_ve_children,
        op_ve_root,
        op_ve_is_connected,
        op_ve_owner_document,
        op_ve_frame_document,
        op_ve_document_version,
        op_ve_unsupported,
        op_ve_fonts_settle,
        op_ve_client_quad,
        op_ve_scroll_size,
        op_ve_client_rect,
        op_ve_create_element,
        op_ve_create_text,
        op_ve_append,
        op_ve_insert_before,
        op_ve_remove,
        op_ve_text_content,
        op_ve_set_text_content,
        op_ve_attr_get,
        op_ve_attr_set,
        op_ve_attr_remove,
        op_ve_attr_list,
        op_ve_serialize,
        op_ve_set_inner_html,
        op_ve_template_content,
        op_ve_clone,
        op_ve_query_all,
        op_ve_matches,
        op_ve_by_id,
        op_ve_style_get,
        op_ve_style_priority,
        op_ve_style_set,
        op_ve_style_names,
        op_ve_style_text,
        op_ve_computed_get,
        op_ve_text_rects,
        op_ve_computed_names,
        op_ve_set_sheet,
        op_ve_pseudo,
        op_ve_rect,
        op_ve_anim_create,
        op_ve_anim_info,
        op_ve_anim_state,
        op_ve_anim_do,
        op_ve_anim_computed_timing,
        op_ve_anim_set_timing,
        op_ve_anim_set_keyframes,
        op_ve_anim_keyframes,
        op_ve_doc_animations,
        op_ve_node_animations,
        op_ve_timeline_time,
        op_ve_font_faces,
        op_ve_font_load,
        op_ve_style_sheets,
        op_ve_image_prepare,
        op_ve_read_file,
        op_ve_file_exists,
        op_ve_image_size,
        op_ve_video_info,
        op_ve_video_seek,
        op_ve_page_info,
        op_ve_console,
        op_ve_report_error,
        op_ve_eval_result,
        op_ve_timeline_seek,
        op_ve_yield,
        op_ve_canvas_exec,
        op_ve_canvas_reset,
        op_ve_canvas_keep,
        op_ve_canvas_forget,
        op_ve_canvas_get_image,
        op_ve_canvas_put_image,
        op_ve_canvas_data_url,
    ],
);
