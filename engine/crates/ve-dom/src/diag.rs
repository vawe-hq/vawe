//! Where a stage records input it did not understand, so the render can fail instead of drawing a wrong frame.
//! One list per thread: the page renders on one thread, and the renderer drains the list after each frame.

use std::cell::RefCell;
use std::fmt;

/// One thing the engine cannot draw as written. `element` and `property` may be empty when the stage does not know them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsupported {
    pub element: String,
    pub property: String,
    pub value: String,
    pub reason: String,
    /// A warning does not stop the render; it only tells the caller the frames may differ on another machine.
    pub warning: bool,
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.warning {
            f.write_str("warning: ")?;
        }
        if !self.element.is_empty() {
            write!(f, "{}: ", self.element)?;
        }
        if !self.property.is_empty() {
            write!(f, "{}: {}", self.property, self.value)?;
            if !self.reason.is_empty() {
                write!(f, " ({})", self.reason)?;
            }
            return Ok(());
        }
        f.write_str(&self.reason)
    }
}

thread_local! {
    static RECORDED: RefCell<Vec<Unsupported>> = const { RefCell::new(Vec::new()) };
}

/// Records one unsupported value. Repeats are kept once.
pub fn record(item: Unsupported) {
    RECORDED.with(|r| {
        let mut r = r.borrow_mut();
        if !r.contains(&item) {
            r.push(item);
        }
    });
}

/// Records an unsupported css `property: value`.
pub fn unsupported(property: &str, value: &str, reason: &str) {
    record(Unsupported { element: String::new(), property: property.into(), value: value.into(), reason: reason.into(), warning: false });
}

/// Records a css `property: value` that renders, but not the same on every machine.
pub fn warn(property: &str, value: &str, reason: &str) {
    record(Unsupported { element: String::new(), property: property.into(), value: value.into(), reason: reason.into(), warning: true });
}

/// Records a failure that has no property, e.g. a layout error.
pub fn problem(message: impl Into<String>) {
    record(Unsupported { element: String::new(), property: String::new(), value: String::new(), reason: message.into(), warning: false });
}

/// Returns and clears everything recorded on this thread.
pub fn take() -> Vec<Unsupported> {
    RECORDED.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

/// As `take`, as display strings.
pub fn take_problems() -> Vec<String> {
    take().iter().map(ToString::to_string).collect()
}
