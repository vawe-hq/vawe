//! Animations (the "player" half of Web Animations) and the document timeline that seeks them.
//! Time never advances by itself: `AnimationTimeline::seek(ms)` is the only clock, so every state is a pure function of the calls made.

use crate::css::CssAnimationSpec;
use crate::effect::{Effect, KeyframeInput, SampleContext, with_easings_of};
use crate::timing::{ComputedTiming, Phase};
use crate::value::AnimValue;
use std::collections::BTreeMap;
use ve_dom::NodeId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnimationId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayState {
    Idle,
    Running,
    Paused,
    Finished,
}

impl PlayState {
    pub fn name(self) -> &'static str {
        match self {
            PlayState::Idle => "idle",
            PlayState::Running => "running",
            PlayState::Paused => "paused",
            PlayState::Finished => "finished",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnimationSource {
    Waapi,
    /// A CSS animation; `order` is its place in the element's `animation-name` list.
    Css {
        name: String,
        order: u32,
    },
}

#[derive(Clone, Debug)]
pub struct Animation {
    pub id: AnimationId,
    pub source: AnimationSource,
    pub effect: Effect,
    pub label: String,
    start_time: Option<f64>,
    hold_time: Option<f64>,
    rate: f64,
    css_dead: bool,
}

/// One sampled property value for a node at the current seek time. `value.css()` prints it for the style system.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimatedValue {
    pub node: NodeId,
    pub property: String,
    pub value: AnimValue,
}

/// A custom property has no longhand type: the cascade reads its text through `var()`.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimatedCustomValue {
    pub node: NodeId,
    pub name: String,
    pub value: String,
    /// The value was computed from the page without animations: a `var()` or a missing first or last keyframe.
    pub reads_page: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AnimationTimeline {
    animations: Vec<Animation>,
    css_keyframes: BTreeMap<String, Vec<KeyframeInput>>,
    now_ms: f64,
    version: u64,
}

impl AnimationTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    /// The timeline's current time in ms: the last `seek`.
    pub fn current_time(&self) -> f64 {
        self.now_ms
    }

    /// Bumps on every change a sampled value could depend on (a seek, any animation call).
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn seek(&mut self, ms: f64) {
        self.now_ms = ms;
        self.version += 1;
        self.update_all();
    }

    /// Creates an idle animation (what `new Animation(effect)` does).
    pub fn add(&mut self, effect: Effect, source: AnimationSource) -> AnimationId {
        let id = AnimationId(self.animations.len() as u32);
        self.animations.push(Animation { id, source, effect, label: String::new(), start_time: None, hold_time: None, rate: 1.0, css_dead: false });
        self.version += 1;
        id
    }

    /// `element.animate()`: add and play.
    pub fn animate(&mut self, effect: Effect) -> AnimationId {
        let id = self.add(effect, AnimationSource::Waapi);
        let _ = self.play(id);
        id
    }

    pub fn get(&self, id: AnimationId) -> Option<&Animation> {
        self.animations.get(id.0 as usize)
    }

    pub fn effect_mut(&mut self, id: AnimationId) -> Option<&mut Effect> {
        self.version += 1;
        self.animations.get_mut(id.0 as usize).map(|a| &mut a.effect)
    }

    pub fn set_label(&mut self, id: AnimationId, label: &str) {
        if let Some(a) = self.animations.get_mut(id.0 as usize) {
            a.label = label.to_string();
        }
    }

    pub fn len(&self) -> usize {
        self.animations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.animations.is_empty()
    }

    fn anim(&self, id: AnimationId) -> &Animation {
        &self.animations[id.0 as usize]
    }

    fn anim_mut(&mut self, id: AnimationId) -> &mut Animation {
        self.version += 1;
        &mut self.animations[id.0 as usize]
    }

    // ---- state ----------------------------------------------------------------------------------------------------

    pub fn current_time_of(&self, id: AnimationId) -> Option<f64> {
        self.anim(id).current_time(self.now_ms)
    }

    pub fn start_time_of(&self, id: AnimationId) -> Option<f64> {
        self.anim(id).start_time
    }

    pub fn playback_rate_of(&self, id: AnimationId) -> f64 {
        self.anim(id).rate
    }

    pub fn play_state(&self, id: AnimationId) -> PlayState {
        self.anim(id).play_state(self.now_ms)
    }

    pub fn computed_timing(&self, id: AnimationId) -> ComputedTiming {
        let a = self.anim(id);
        a.effect.timing.compute(a.current_time(self.now_ms), a.rate < 0.0)
    }

    /// Animations that are current or in effect: what `getAnimations()` lists.
    pub fn is_relevant(&self, id: AnimationId) -> bool {
        let a = self.anim(id);
        if a.css_dead || a.play_state(self.now_ms) == PlayState::Idle {
            return false;
        }
        let c = self.computed_timing(id);
        c.progress.is_some() || matches!(c.phase, Phase::Before | Phase::Active) || (a.rate < 0.0 && c.phase == Phase::After)
    }

    /// `element.getAnimations()` for one node, in creation order.
    pub fn animations_of(&self, node: NodeId) -> Vec<AnimationId> {
        self.relevant().into_iter().filter(|id| self.anim(*id).effect.target == Some(node)).collect()
    }

    /// `document.getAnimations()`: CSS animations first, then script animations, each in creation order.
    pub fn relevant(&self) -> Vec<AnimationId> {
        let mut css: Vec<&Animation> = self.animations.iter().filter(|a| matches!(a.source, AnimationSource::Css { .. })).collect();
        css.sort_by_key(|a| match &a.source {
            AnimationSource::Css { order, .. } => (*order, a.id),
            AnimationSource::Waapi => (0, a.id),
        });
        css.into_iter().chain(self.animations.iter().filter(|a| a.source == AnimationSource::Waapi)).map(|a| a.id).filter(|id| self.is_relevant(*id)).collect()
    }

    // ---- control --------------------------------------------------------------------------------------------------

    pub fn play(&mut self, id: AnimationId) -> Result<(), String> {
        let now = self.now_ms;
        self.anim_mut(id).play(now)
    }

    pub fn pause(&mut self, id: AnimationId) -> Result<(), String> {
        let now = self.now_ms;
        self.anim_mut(id).pause(now)
    }

    pub fn finish(&mut self, id: AnimationId) -> Result<(), String> {
        let now = self.now_ms;
        self.anim_mut(id).finish(now)
    }

    pub fn cancel(&mut self, id: AnimationId) {
        self.anim_mut(id).cancel();
    }

    pub fn reverse(&mut self, id: AnimationId) -> Result<(), String> {
        let now = self.now_ms;
        let a = self.anim_mut(id);
        let saved = a.clone();
        let rate = -a.rate;
        a.set_playback_rate(rate, now);
        let result = a.play(now);
        if result.is_err() {
            *a = saved;
        }
        result
    }

    pub fn set_current_time(&mut self, id: AnimationId, t: Option<f64>) -> Result<(), String> {
        let now = self.now_ms;
        self.anim_mut(id).set_current_time(t, now)
    }

    pub fn set_start_time(&mut self, id: AnimationId, t: Option<f64>) {
        let now = self.now_ms;
        self.anim_mut(id).set_start_time(t, now);
    }

    pub fn set_playback_rate(&mut self, id: AnimationId, rate: f64) {
        let now = self.now_ms;
        self.anim_mut(id).set_playback_rate(rate, now);
    }

    fn update_all(&mut self) {
        let now = self.now_ms;
        for a in &mut self.animations {
            a.update_finished(now, false);
        }
    }

    // ---- CSS animations -------------------------------------------------------------------------------------------

    pub fn register_css_keyframes(&mut self, name: &str, frames: Vec<KeyframeInput>) {
        self.css_keyframes.insert(name.to_string(), frames);
        self.version += 1;
    }

    /// Every `@keyframes` of the sheets, the last of a name winning. Animations of a rewritten rule take its frames and
    /// keep their times; those of a removed rule end.
    pub fn set_css_keyframes(&mut self, rules: Vec<(String, Vec<KeyframeInput>)>, ctx: &dyn SampleContext) {
        let next: BTreeMap<String, Vec<KeyframeInput>> = rules.into_iter().collect();
        if next == self.css_keyframes {
            return;
        }
        let last = std::mem::replace(&mut self.css_keyframes, next);
        for a in self.animations.iter_mut().filter(|a| !a.css_dead) {
            let AnimationSource::Css { name, .. } = &a.source else { continue };
            match self.css_keyframes.get(name) {
                Some(frames) if last.get(name) != Some(frames) => {
                    let frames = a.effect.target.map_or_else(|| frames.clone(), |node| with_easings_of(frames, node, ctx));
                    if let Err(why) = a.effect.set_keyframes(&frames) {
                        ve_dom::diag::unsupported("@keyframes", name, &why);
                    }
                }
                Some(_) => {}
                None => {
                    a.cancel();
                    a.css_dead = true;
                }
            }
        }
        self.version += 1;
    }

    pub fn css_keyframes(&self, name: &str) -> Option<&[KeyframeInput]> {
        self.css_keyframes.get(name).map(Vec::as_slice)
    }

    /// Makes the CSS animations of `node` match `specs`: starts new ones now, retimes kept ones, cancels removed ones.
    pub fn sync_css_animations(&mut self, node: NodeId, specs: &[CssAnimationSpec], ctx: &dyn SampleContext) {
        let mut kept: Vec<AnimationId> = Vec::new();
        for (order, spec) in specs.iter().enumerate() {
            let existing = self.animations.iter().find(|a| {
                !a.css_dead
                    && a.effect.target == Some(node)
                    && !kept.contains(&a.id)
                    && matches!(&a.source, AnimationSource::Css { name, .. } if *name == spec.name)
            });
            if let Some(a) = existing {
                let id = a.id;
                kept.push(id);
                let now = self.now_ms;
                let a = self.anim_mut(id);
                a.source = AnimationSource::Css { name: spec.name.clone(), order: order as u32 };
                if a.effect.timing != spec.timing {
                    a.effect.timing = spec.timing.clone();
                }
                let paused = a.play_state(now) == PlayState::Paused;
                if spec.paused && !paused {
                    let _ = a.pause(now);
                } else if !spec.paused && paused {
                    let _ = a.play(now);
                }
                continue;
            }
            let Some(frames) = self.css_keyframes.get(&spec.name).map(|f| with_easings_of(f, node, ctx)) else { continue };
            let effect = match Effect::new(Some(node), &frames, spec.timing.clone(), spec.easing.clone()) {
                Ok(effect) => effect,
                Err(why) => {
                    ve_dom::diag::unsupported("@keyframes", &spec.name, &why);
                    continue;
                }
            };
            let id = self.add(effect, AnimationSource::Css { name: spec.name.clone(), order: order as u32 });
            let now = self.now_ms;
            let a = self.anim_mut(id);
            let _ = a.play(now);
            if spec.paused {
                let _ = a.pause(now);
            }
            kept.push(id);
        }
        let now = self.now_ms;
        for a in self.animations.iter_mut() {
            if a.effect.target == Some(node) && matches!(a.source, AnimationSource::Css { .. }) && !a.css_dead && !kept.contains(&a.id) {
                a.cancel();
                a.css_dead = true;
                let _ = now;
            }
        }
        self.version += 1;
    }

    // ---- sampling -------------------------------------------------------------------------------------------------

    /// Calls `visit` with each effect in force now, its target and its progress; a later one overrides an earlier one.
    fn each_active(&mut self, mut visit: impl FnMut(&mut Effect, NodeId, f64)) {
        let now = self.now_ms;
        let mut order: Vec<usize> = (0..self.animations.len()).collect();
        order.sort_by_key(|&i| match &self.animations[i].source {
            AnimationSource::Css { order, .. } => (0u8, *order, i),
            AnimationSource::Waapi => (1u8, 0, i),
        });
        for i in order {
            let a = &mut self.animations[i];
            if a.css_dead {
                continue;
            }
            let Some(node) = a.effect.target else { continue };
            let timing = a.effect.timing.compute(a.current_time(now), a.rate < 0.0);
            let Some(progress) = timing.progress else { continue };
            visit(&mut a.effect, node, progress);
        }
    }

    /// The properties of every animation that is current or in effect, by node.
    pub fn targets(&self) -> BTreeMap<NodeId, Vec<String>> {
        let mut out: BTreeMap<NodeId, Vec<String>> = BTreeMap::new();
        for id in self.relevant() {
            let effect = &self.anim(id).effect;
            let Some(node) = effect.target else { continue };
            out.entry(node).or_default().extend(effect.properties().into_iter().filter(|p| !p.starts_with("--")).map(str::to_string));
        }
        out
    }

    /// The value of every animated custom property at the current time, by node and name.
    pub fn sample_custom(&mut self, ctx: &dyn SampleContext) -> Vec<AnimatedCustomValue> {
        let mut out: BTreeMap<(NodeId, String), (String, bool)> = BTreeMap::new();
        let mut scratch = Vec::new();
        self.each_active(|effect, node, progress| {
            effect.sample_custom(progress, ctx, &mut scratch);
            out.extend(scratch.drain(..).map(|(name, value, reads_page)| ((node, name), (value, reads_page))));
        });
        out.into_iter().map(|((node, name), (value, reads_page))| AnimatedCustomValue { node, name, value, reads_page }).collect()
    }

    /// The animated value of every longhand of every node at the current time. A later animation overrides an earlier one.
    pub fn sample(&mut self, ctx: &dyn SampleContext) -> Vec<AnimatedValue> {
        let mut out: BTreeMap<(NodeId, String), AnimValue> = BTreeMap::new();
        let mut scratch = Vec::new();
        self.each_active(|effect, node, progress| {
            effect.sample(progress, ctx, &mut scratch);
            out.extend(scratch.drain(..).map(|(prop, value)| ((node, prop), value)));
        });
        out.into_iter().map(|((node, property), value)| AnimatedValue { node, property, value }).collect()
    }
}

impl Animation {
    fn end(&self) -> f64 {
        self.effect.timing.end_time()
    }

    fn current_time(&self, now: f64) -> Option<f64> {
        if let Some(h) = self.hold_time {
            return Some(h);
        }
        let s = self.start_time?;
        Some((now - s) * self.rate)
    }

    fn is_finished_at(&self, cur: f64) -> bool {
        (self.rate > 0.0 && cur >= self.end()) || (self.rate < 0.0 && cur <= 0.0)
    }

    fn play_state(&self, now: f64) -> PlayState {
        let Some(cur) = self.current_time(now) else { return PlayState::Idle };
        if self.start_time.is_none() {
            return PlayState::Paused;
        }
        if self.is_finished_at(cur) { PlayState::Finished } else { PlayState::Running }
    }

    fn set_current_time_silently(&mut self, t: f64, now: f64) {
        if self.hold_time.is_some() || self.start_time.is_none() || self.rate == 0.0 {
            self.hold_time = Some(t);
        } else {
            self.start_time = Some(now - t / self.rate);
        }
    }

    fn set_current_time(&mut self, t: Option<f64>, now: f64) -> Result<(), String> {
        match t {
            None if self.current_time(now).is_some() => Err("currentTime cannot be set to null".into()),
            None => Ok(()),
            Some(t) if !t.is_finite() => Err("currentTime must be finite".into()),
            Some(t) => {
                self.set_current_time_silently(t, now);
                self.update_finished(now, true);
                Ok(())
            }
        }
    }

    fn set_start_time(&mut self, t: Option<f64>, now: f64) {
        match t {
            Some(s) => {
                let previous = self.current_time(now);
                self.start_time = Some(s);
                if self.rate != 0.0 {
                    self.hold_time = None;
                } else if self.hold_time.is_none() {
                    self.hold_time = previous;
                }
            }
            None => {
                let cur = self.current_time(now);
                self.start_time = None;
                self.hold_time = cur;
            }
        }
        self.update_finished(now, true);
    }

    fn set_playback_rate(&mut self, rate: f64, now: f64) {
        let previous = self.current_time(now);
        self.rate = rate;
        if let Some(p) = previous {
            self.set_current_time_silently(p, now);
        }
        self.update_finished(now, true);
    }

    fn play(&mut self, now: f64) -> Result<(), String> {
        let cur = self.current_time(now);
        let end = self.end();
        if self.rate > 0.0 && cur.is_none_or(|c| c < 0.0 || c >= end) {
            self.hold_time = Some(0.0);
        } else if self.rate < 0.0 && cur.is_none_or(|c| c <= 0.0 || c > end) {
            if end.is_infinite() {
                return Err("cannot play in reverse an animation with an infinite end time".into());
            }
            self.hold_time = Some(end);
        } else if self.rate == 0.0 && cur.is_none() {
            self.hold_time = Some(0.0);
        }
        if let Some(h) = self.hold_time {
            self.start_time = Some(if self.rate == 0.0 { now } else { now - h / self.rate });
            if self.rate != 0.0 {
                self.hold_time = None;
            }
        } else if self.start_time.is_none() {
            self.start_time = Some(now);
        }
        Ok(())
    }

    fn pause(&mut self, now: f64) -> Result<(), String> {
        if self.play_state(now) == PlayState::Paused {
            return Ok(());
        }
        let cur = match self.current_time(now) {
            Some(c) => c,
            None if self.rate >= 0.0 => 0.0,
            None => {
                let end = self.end();
                if end.is_infinite() {
                    return Err("cannot pause in reverse an animation with an infinite end time".into());
                }
                end
            }
        };
        self.hold_time = Some(cur);
        self.start_time = None;
        Ok(())
    }

    fn finish(&mut self, now: f64) -> Result<(), String> {
        if self.rate == 0.0 {
            return Err("cannot finish an animation with a playback rate of 0".into());
        }
        let end = self.end();
        if self.rate > 0.0 && end.is_infinite() {
            return Err("cannot finish an animation with an infinite end time".into());
        }
        let limit = if self.rate > 0.0 { end } else { 0.0 };
        self.set_current_time_silently(limit, now);
        if self.start_time.is_none() {
            self.start_time = Some(now - limit / self.rate);
        }
        self.update_finished(now, true);
        Ok(())
    }

    fn cancel(&mut self) {
        self.hold_time = None;
        self.start_time = None;
    }

    /// Spec "update the finished state". When only the timeline moved, a held time does not count: an animation that
    /// finished runs again when the timeline goes back before its end.
    fn update_finished(&mut self, now: f64, did_seek: bool) {
        let Some(start) = self.start_time else { return };
        if self.rate == 0.0 {
            return;
        }
        let held = self.hold_time.filter(|_| did_seek);
        let cur = held.unwrap_or((now - start) * self.rate);
        if self.is_finished_at(cur) && self.end().is_finite() {
            let (limit, previous) = (if self.rate > 0.0 { self.end() } else { 0.0 }, self.hold_time);
            self.hold_time = Some(match (did_seek, self.rate > 0.0) {
                (true, _) => cur,
                (false, true) => previous.unwrap_or(limit).max(limit),
                (false, false) => previous.unwrap_or(limit).min(limit),
            });
        } else {
            if let Some(h) = held {
                self.start_time = Some(now - h / self.rate);
            }
            self.hold_time = None;
        }
    }
}
