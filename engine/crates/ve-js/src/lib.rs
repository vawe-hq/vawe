//! One V8 isolate (deno_core) per page, bound to one `Document` and one `AnimationTimeline`.
//! The isolate is not Send: the thread that creates a `JsPage` owns it for life.

use deno_core::{JsRuntime, OpState, RuntimeOptions, op2};
use ve_anim::AnimationTimeline;
use ve_dom::Document;

#[derive(Debug, thiserror::Error)]
pub enum JsError {
    #[error("script {name} failed: {message}")]
    Script { name: String, message: String },
}

/// What the ops see through `OpState`.
pub struct PageState {
    pub document: Document,
    pub timeline: AnimationTimeline,
}

#[op2(fast)]
fn op_ve_node_count(state: &mut OpState) -> u32 {
    state.borrow::<PageState>().document.len() as u32
}

deno_core::extension!(ve_page, ops = [op_ve_node_count]);

pub struct JsPage {
    runtime: JsRuntime,
}

impl JsPage {
    pub fn new(document: Document) -> Result<JsPage, JsError> {
        let runtime = JsRuntime::new(RuntimeOptions { extensions: vec![ve_page::init()], ..Default::default() });
        runtime.op_state().borrow_mut().put(PageState { document, timeline: AnimationTimeline::new() });
        let mut page = JsPage { runtime };
        page.run_script("ve:bootstrap", include_str!("../js/bootstrap.js"))?;
        Ok(page)
    }

    pub fn run_script(&mut self, name: &str, source: &str) -> Result<(), JsError> {
        let name: &'static str = Box::leak(name.to_string().into_boxed_str());
        self.runtime
            .execute_script(name, source.to_string())
            .map(|_| ())
            .map_err(|e| JsError::Script { name: name.to_string(), message: e.to_string() })
    }

    /// Seeks the page to `t_ms`: the page clock, then `window.seek`, then the timeline.
    pub fn seek(&mut self, t_ms: f64) -> Result<(), JsError> {
        self.run_script("ve:seek", &format!("globalThis.__veSeek({})", t_ms / 1000.0))?;
        self.runtime.op_state().borrow_mut().borrow_mut::<PageState>().timeline.seek(t_ms);
        Ok(())
    }

    pub fn with_state<R>(&mut self, f: impl FnOnce(&mut PageState) -> R) -> R {
        let state = self.runtime.op_state();
        let mut state = state.borrow_mut();
        f(state.borrow_mut::<PageState>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_sees_the_document() {
        let mut page = JsPage::new(Document::parse("<body><p>x</p>")).unwrap();
        let n = page.with_state(|s| s.document.len());
        page.run_script("t", &format!("if (Deno.core.ops.op_ve_node_count() !== {n}) throw new Error('count')")).unwrap();
        assert!(page.run_script("t2", "throw new Error('boom')").is_err());
        page.seek(500.0).unwrap();
    }
}
