//! The DOM API surface the engine promises. `vawe-engine check` scans page scripts against these lists.
//! The ve-js agent moves an entry from `UNSUPPORTED` to `SUPPORTED` when its op lands.

/// The MVP subset (owner-approved list first, then the companions the list implies).
pub const SUPPORTED_DOM_APIS: &[&str] = &[
    "animate",
    "style",
    "querySelector",
    "querySelectorAll",
    "document.fonts",
    "fonts.ready",
    "getBoundingClientRect",
    "createElement",
    "textContent",
    "setAttribute",
    "getElementById",
    "appendChild",
    "getContext",
    "innerHTML",
    "classList",
    "children",
    "parentElement",
    "documentElement",
    "getAnimations",
    "getAttribute",
    "hasAttribute",
    "removeAttribute",
    "removeChild",
    "createTextNode",
];

/// APIs the engine answers with null so that the page takes its fallback path (`getContext('2d')` is real now; webgl is in the unsupported list).
pub const NULL_FALLBACK_APIS: &[&str] = &[];

/// (regex, label): APIs found in real pages that the engine does not provide yet.
pub const UNSUPPORTED_DOM_APIS: &[(&str, &str)] = &[
    (r"\bIntersectionObserver\b", "IntersectionObserver"),
    (r"\bResizeObserver\b", "ResizeObserver"),
    (r"\bMutationObserver\b", "MutationObserver"),
    (r"\bcustomElements\b", "customElements"),
    (r"\battachShadow\b", "attachShadow"),
    (r#"\bgetContext\(\s*['"](?:webgl2?|experimental-webgl)['"]"#, "getContext(webgl)"),
    (r"\bWebGLRenderer\b", "WebGLRenderer (render with Chrome; three's WebGPURenderer runs in the engine)"),
    (r"\bfetch\(", "fetch"),
    (r"\bXMLHttpRequest\b", "XMLHttpRequest"),
    (r"\bnew\s+Worker\b", "Worker"),
    (r"\bWebSocket\b", "WebSocket"),
    (r"\bAudioContext\b", "AudioContext"),
    (r"\binsertAdjacentHTML\b", "insertAdjacentHTML"),
    (r"\binsertBefore\b", "insertBefore"),
    (r"\bcloneNode\b", "cloneNode"),
    (r"\bcreateElementNS\b", "createElementNS"),
    (r"\bgetComputedStyle\b", "getComputedStyle"),
    (r"\bmatchMedia\b", "matchMedia"),
    (r"\bgetElementsByClassName\b", "getElementsByClassName"),
    (r"\bgetElementsByTagName\b", "getElementsByTagName"),
    (r"\bscrollIntoView\b", "scrollIntoView"),
    (r"\bnew\s+Image\b", "new Image"),
    (r"\bdocument\.write\b", "document.write"),
];
