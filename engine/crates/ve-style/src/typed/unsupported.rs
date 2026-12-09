//! A declaration the engine cannot render exactly. It is recorded, never dropped.

/// One declaration that is not supported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsupported {
    /// The element (`div#a.b`) or, for a stylesheet-level finding, the selector or `<stylesheet>`.
    pub element: String,
    pub property: String,
    pub value: String,
    pub reason: String,
}

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}: {} ({})", self.element, self.property, self.value, self.reason)
    }
}
