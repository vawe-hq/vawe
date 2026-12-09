//! A small selector engine for `querySelector`, `matches` and the fallback cascade: type, universal, id, class, attribute,
//! the four combinators, and the structural pseudo-classes pages use. The style crate owns the full engine; a `PageHost`
//! can replace this one.

use ve_dom::{Document, NodeId};

#[derive(Clone, Debug, PartialEq)]
enum AttrOp {
    Exists,
    Eq,
    Includes,
    Dash,
    Prefix,
    Suffix,
    Substring,
}

#[derive(Clone, Debug)]
struct AttrSel {
    name: String,
    op: AttrOp,
    value: String,
    insensitive: bool,
}

#[derive(Clone, Debug)]
enum Pseudo {
    Root,
    FirstChild,
    LastChild,
    OnlyChild,
    FirstOfType,
    LastOfType,
    OnlyOfType,
    Empty,
    Nth { a: i64, b: i64, from_last: bool, of_type: bool },
    Not(Vec<Complex>),
    Is(Vec<Complex>),
    Never,
}

#[derive(Clone, Debug, Default)]
struct Compound {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attrs: Vec<AttrSel>,
    pseudos: Vec<Pseudo>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Comb {
    Descendant,
    Child,
    Next,
    Later,
}

#[derive(Clone, Debug)]
pub struct Complex {
    /// Left to right; each compound after the first carries the combinator that joins it to the previous one.
    parts: Vec<(Comb, Compound)>,
}

#[derive(Clone, Debug)]
pub struct SelectorList {
    pub list: Vec<Complex>,
}

impl SelectorList {
    pub fn parse(text: &str) -> Result<SelectorList, String> {
        let mut p = Parser { s: text.chars().collect(), i: 0 };
        let list = p.list(false)?;
        p.ws();
        if p.i < p.s.len() {
            return Err(format!("'{text}' is not a valid selector"));
        }
        Ok(SelectorList { list })
    }

    pub fn matches(&self, doc: &Document, node: NodeId) -> bool {
        self.list.iter().any(|c| match_complex(doc, node, c, c.parts.len() - 1))
    }

    /// Highest specificity among the selectors of the list that match.
    pub fn matching_specificity(&self, doc: &Document, node: NodeId) -> Option<u32> {
        self.list.iter().filter(|c| match_complex(doc, node, c, c.parts.len() - 1)).map(specificity).max()
    }
}

fn specificity(c: &Complex) -> u32 {
    let (mut a, mut b, mut d) = (0u32, 0u32, 0u32);
    for (_, comp) in &c.parts {
        compound_spec(comp, &mut a, &mut b, &mut d);
    }
    a * 10000 + b * 100 + d
}

fn compound_spec(c: &Compound, a: &mut u32, b: &mut u32, d: &mut u32) {
    if c.id.is_some() {
        *a += 1;
    }
    *b += (c.classes.len() + c.attrs.len()) as u32;
    if c.tag.is_some() {
        *d += 1;
    }
    for p in &c.pseudos {
        match p {
            Pseudo::Not(l) | Pseudo::Is(l) => {
                let m = l.iter().map(specificity).max().unwrap_or(0);
                *a += m / 10000;
                *b += (m / 100) % 100;
                *d += m % 100;
            }
            _ => *b += 1,
        }
    }
}

struct Parser {
    s: Vec<char>,
    i: usize,
}

impl Parser {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn ident(&mut self) -> String {
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '-' || c == '_' || !c.is_ascii() {
                out.push(c);
                self.i += 1;
            } else if c == '\\' && self.i + 1 < self.s.len() {
                out.push(self.s[self.i + 1]);
                self.i += 2;
            } else {
                break;
            }
        }
        out
    }

    fn list(&mut self, inner: bool) -> Result<Vec<Complex>, String> {
        let mut out = vec![self.complex(inner)?];
        loop {
            self.ws();
            match self.peek() {
                Some(',') => {
                    self.i += 1;
                    out.push(self.complex(inner)?);
                }
                _ => return Ok(out),
            }
        }
    }

    fn complex(&mut self, inner: bool) -> Result<Complex, String> {
        self.ws();
        let mut parts = Vec::new();
        let mut comb = Comb::Descendant;
        loop {
            let c = self.compound()?;
            parts.push((comb, c));
            let before = self.i;
            self.ws();
            let had_ws = self.i > before;
            match self.peek() {
                None | Some(',') => break,
                Some(')') if inner => break,
                Some('>') => {
                    self.i += 1;
                    comb = Comb::Child;
                }
                Some('+') => {
                    self.i += 1;
                    comb = Comb::Next;
                }
                Some('~') => {
                    self.i += 1;
                    comb = Comb::Later;
                }
                Some(_) if had_ws => comb = Comb::Descendant,
                Some(c) => return Err(format!("unexpected '{c}' in selector")),
            }
            self.ws();
        }
        Ok(Complex { parts })
    }

    fn compound(&mut self) -> Result<Compound, String> {
        let mut c = Compound::default();
        let mut any = false;
        loop {
            match self.peek() {
                Some('*') => {
                    self.i += 1;
                    any = true;
                }
                Some('#') => {
                    self.i += 1;
                    c.id = Some(self.ident());
                    any = true;
                }
                Some('.') => {
                    self.i += 1;
                    c.classes.push(self.ident());
                    any = true;
                }
                Some('[') => {
                    self.i += 1;
                    c.attrs.push(self.attr()?);
                    any = true;
                }
                Some(':') => {
                    self.i += 1;
                    let pseudo_element = self.peek() == Some(':');
                    if pseudo_element {
                        self.i += 1;
                    }
                    let name = self.ident().to_ascii_lowercase();
                    let p = if pseudo_element { Pseudo::Never } else { self.pseudo(&name)? };
                    if pseudo_element {
                        self.skip_args();
                    }
                    c.pseudos.push(p);
                    any = true;
                }
                Some(ch) if ch.is_alphabetic() || ch == '_' || ch == '-' || ch == '\\' => {
                    let name = self.ident();
                    c.tag = Some(name.to_ascii_lowercase());
                    any = true;
                }
                _ => break,
            }
        }
        if !any {
            return Err("empty selector".into());
        }
        Ok(c)
    }

    fn skip_args(&mut self) {
        if self.peek() == Some('(') {
            let mut depth = 0;
            while let Some(ch) = self.peek() {
                self.i += 1;
                if ch == '(' {
                    depth += 1;
                } else if ch == ')' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
        }
    }

    fn pseudo(&mut self, name: &str) -> Result<Pseudo, String> {
        Ok(match name {
            "root" => Pseudo::Root,
            "first-child" => Pseudo::FirstChild,
            "last-child" => Pseudo::LastChild,
            "only-child" => Pseudo::OnlyChild,
            "first-of-type" => Pseudo::FirstOfType,
            "last-of-type" => Pseudo::LastOfType,
            "only-of-type" => Pseudo::OnlyOfType,
            "empty" => Pseudo::Empty,
            "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
                let arg = self.paren_text()?;
                let (a, b) = parse_nth(&arg).ok_or_else(|| format!("bad :{name}({arg})"))?;
                Pseudo::Nth { a, b, from_last: name.contains("last"), of_type: name.contains("of-type") }
            }
            "not" | "is" | "where" | "matches" | "any" => {
                if self.peek() != Some('(') {
                    return Err(format!(":{name} needs arguments"));
                }
                self.i += 1;
                let list = self.list(true)?;
                self.ws();
                if self.peek() != Some(')') {
                    return Err(format!("unclosed :{name}("));
                }
                self.i += 1;
                if name == "not" { Pseudo::Not(list) } else { Pseudo::Is(list) }
            }
            "before" | "after" | "first-line" | "first-letter" | "hover" | "active" | "focus" | "focus-visible" | "focus-within" | "visited" | "link" | "checked"
            | "disabled" | "selection" | "target" | "placeholder-shown" => {
                self.skip_args();
                Pseudo::Never
            }
            "enabled" | "any-link" | "scope" => Pseudo::Is(vec![]),
            other => {
                self.skip_args();
                return Err(format!("unsupported pseudo-class :{other}"));
            }
        })
    }

    fn paren_text(&mut self) -> Result<String, String> {
        if self.peek() != Some('(') {
            return Err("expected '('".into());
        }
        self.i += 1;
        let mut depth = 1;
        let mut out = String::new();
        while let Some(ch) = self.peek() {
            self.i += 1;
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(out);
                    }
                }
                _ => {}
            }
            out.push(ch);
        }
        Err("unclosed '('".into())
    }

    fn attr(&mut self) -> Result<AttrSel, String> {
        self.ws();
        let name = self.ident().to_ascii_lowercase();
        self.ws();
        let op = match self.peek() {
            Some(']') => {
                self.i += 1;
                return Ok(AttrSel { name, op: AttrOp::Exists, value: String::new(), insensitive: false });
            }
            Some('=') => {
                self.i += 1;
                AttrOp::Eq
            }
            Some(c @ ('~' | '|' | '^' | '$' | '*')) if self.s.get(self.i + 1) == Some(&'=') => {
                self.i += 2;
                match c {
                    '~' => AttrOp::Includes,
                    '|' => AttrOp::Dash,
                    '^' => AttrOp::Prefix,
                    '$' => AttrOp::Suffix,
                    _ => AttrOp::Substring,
                }
            }
            _ => return Err("bad attribute selector".into()),
        };
        self.ws();
        let value = match self.peek() {
            Some(q @ ('"' | '\'')) => {
                self.i += 1;
                let mut v = String::new();
                while let Some(ch) = self.peek() {
                    self.i += 1;
                    if ch == q {
                        break;
                    }
                    if ch == '\\' {
                        if let Some(n) = self.peek() {
                            v.push(n);
                            self.i += 1;
                            continue;
                        }
                    }
                    v.push(ch);
                }
                v
            }
            _ => self.ident(),
        };
        self.ws();
        let mut insensitive = false;
        if matches!(self.peek(), Some('i' | 'I')) {
            insensitive = true;
            self.i += 1;
            self.ws();
        }
        if self.peek() != Some(']') {
            return Err("unclosed attribute selector".into());
        }
        self.i += 1;
        Ok(AttrSel { name, op, value, insensitive })
    }
}

fn parse_nth(arg: &str) -> Option<(i64, i64)> {
    let t: String = arg.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    match t.as_str() {
        "odd" => return Some((2, 1)),
        "even" => return Some((2, 0)),
        _ => {}
    }
    if let Some(pos) = t.find('n') {
        let a = match &t[..pos] {
            "" | "+" => 1,
            "-" => -1,
            s => s.parse().ok()?,
        };
        let rest = &t[pos + 1..];
        let b = if rest.is_empty() { 0 } else { rest.parse().ok()? };
        Some((a, b))
    } else {
        Some((0, t.parse().ok()?))
    }
}

fn match_complex(doc: &Document, node: NodeId, c: &Complex, idx: usize) -> bool {
    let (comb, comp) = &c.parts[idx];
    if !match_compound(doc, node, comp) {
        return false;
    }
    if idx == 0 {
        return true;
    }
    match comb {
        Comb::Child => doc.parent(node).is_some_and(|p| match_complex(doc, p, c, idx - 1)),
        Comb::Descendant => {
            let mut cur = doc.parent(node);
            while let Some(p) = cur {
                if match_complex(doc, p, c, idx - 1) {
                    return true;
                }
                cur = doc.parent(p);
            }
            false
        }
        Comb::Next => element_sibling(doc, node, -1).is_some_and(|s| match_complex(doc, s, c, idx - 1)),
        Comb::Later => {
            let mut cur = element_sibling(doc, node, -1);
            while let Some(s) = cur {
                if match_complex(doc, s, c, idx - 1) {
                    return true;
                }
                cur = element_sibling(doc, s, -1);
            }
            false
        }
    }
}

fn element_sibling(doc: &Document, node: NodeId, dir: i32) -> Option<NodeId> {
    let parent = doc.parent(node)?;
    let sibs: Vec<NodeId> = doc.children(parent).iter().copied().filter(|&c| doc.element(c).is_some()).collect();
    let pos = sibs.iter().position(|&c| c == node)? as i32 + dir;
    if pos < 0 { None } else { sibs.get(pos as usize).copied() }
}

fn match_compound(doc: &Document, node: NodeId, c: &Compound) -> bool {
    let Some(el) = doc.element(node) else { return false };
    if let Some(t) = &c.tag {
        if !el.tag.eq_ignore_ascii_case(t) {
            return false;
        }
    }
    if let Some(id) = &c.id {
        if doc.get_attribute(node, "id") != Some(id.as_str()) {
            return false;
        }
    }
    if !c.classes.is_empty() {
        let class = doc.get_attribute(node, "class").unwrap_or("");
        if !c.classes.iter().all(|want| class.split_whitespace().any(|have| have == want)) {
            return false;
        }
    }
    for a in &c.attrs {
        let Some(v) = el.attrs.iter().find(|x| x.name.eq_ignore_ascii_case(&a.name)).map(|x| x.value.as_str()) else { return false };
        let (v, w) = if a.insensitive { (v.to_ascii_lowercase(), a.value.to_ascii_lowercase()) } else { (v.to_string(), a.value.clone()) };
        let ok = match a.op {
            AttrOp::Exists => true,
            AttrOp::Eq => v == w,
            AttrOp::Includes => v.split_whitespace().any(|x| x == w),
            AttrOp::Dash => v == w || v.starts_with(&format!("{w}-")),
            AttrOp::Prefix => !w.is_empty() && v.starts_with(&w),
            AttrOp::Suffix => !w.is_empty() && v.ends_with(&w),
            AttrOp::Substring => !w.is_empty() && v.contains(&w),
        };
        if !ok {
            return false;
        }
    }
    c.pseudos.iter().all(|p| match_pseudo(doc, node, p))
}

fn match_pseudo(doc: &Document, node: NodeId, p: &Pseudo) -> bool {
    let sibs = || -> Vec<NodeId> { doc.parent(node).map(|par| doc.children(par).iter().copied().filter(|&c| doc.element(c).is_some()).collect()).unwrap_or_default() };
    let same_type = |v: Vec<NodeId>| -> Vec<NodeId> {
        let tag = doc.tag(node).map(str::to_string);
        v.into_iter().filter(|&c| doc.tag(c).map(str::to_string) == tag).collect()
    };
    match p {
        Pseudo::Root => doc.parent(node).is_some_and(|par| par == doc.root()) && doc.document_element() == Some(node),
        Pseudo::FirstChild => sibs().first() == Some(&node),
        Pseudo::LastChild => sibs().last() == Some(&node),
        Pseudo::OnlyChild => sibs() == vec![node],
        Pseudo::FirstOfType => same_type(sibs()).first() == Some(&node),
        Pseudo::LastOfType => same_type(sibs()).last() == Some(&node),
        Pseudo::OnlyOfType => same_type(sibs()) == vec![node],
        Pseudo::Empty => doc.children(node).is_empty(),
        Pseudo::Nth { a, b, from_last, of_type } => {
            let mut list = if *of_type { same_type(sibs()) } else { sibs() };
            if *from_last {
                list.reverse();
            }
            let Some(pos) = list.iter().position(|&c| c == node) else { return false };
            let n = pos as i64 + 1;
            if *a == 0 { n == *b } else { (n - b) % a == 0 && (n - b) / a >= 0 }
        }
        Pseudo::Not(l) => !l.iter().any(|c| match_complex(doc, node, c, c.parts.len() - 1)),
        Pseudo::Is(l) => l.is_empty() || l.iter().any(|c| match_complex(doc, node, c, c.parts.len() - 1)),
        Pseudo::Never => false,
    }
}

pub fn query_all(doc: &Document, scope: NodeId, selector: &str) -> Result<Vec<NodeId>, String> {
    let list = SelectorList::parse(selector)?;
    Ok(doc.descendants(scope).into_iter().filter(|&n| n != scope && doc.element(n).is_some() && list.matches(doc, n)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Document {
        Document::parse(
            "<!doctype html><html><head><meta name=duration content=3></head><body class='a b'><div id=x class='w one'><span>1</span><span class=hot>2</span><p>3</p></div><div class=w><b data-k=\"v-1\">z</b></div></body></html>",
        )
    }

    fn texts(d: &Document, sel: &str) -> Vec<String> {
        query_all(d, d.root(), sel).unwrap().into_iter().map(|n| d.text_content(n)).collect()
    }

    #[test]
    fn simple_and_compound() {
        let d = doc();
        assert_eq!(texts(&d, "span"), ["1", "2"]);
        assert_eq!(texts(&d, "span.hot"), ["2"]);
        assert_eq!(texts(&d, "#x > p"), ["3"]);
        assert_eq!(texts(&d, "div.w b"), ["z"]);
        assert_eq!(texts(&d, "meta[name=\"duration\"]").len(), 1);
        assert_eq!(texts(&d, "[data-k|=v]"), ["z"]);
        assert_eq!(texts(&d, "span, p"), ["1", "2", "3"]);
    }

    #[test]
    fn combinators_and_pseudos() {
        let d = doc();
        assert_eq!(texts(&d, "span + span"), ["2"]);
        assert_eq!(texts(&d, "span ~ p"), ["3"]);
        assert_eq!(texts(&d, "div > :first-child"), ["1", "z"]);
        assert_eq!(texts(&d, "span:not(.hot)"), ["1"]);
        assert_eq!(texts(&d, "div :nth-child(2n)"), ["2"]);
        assert_eq!(texts(&d, ":root > body").len(), 1);
        assert_eq!(texts(&d, "div::before").len(), 0);
    }

    #[test]
    fn invalid_selectors_are_errors() {
        assert!(SelectorList::parse("div >").is_err());
        assert!(SelectorList::parse("").is_err());
        assert!(SelectorList::parse("a[").is_err());
    }

    #[test]
    fn specificity_orders_id_over_class() {
        let d = doc();
        let x = d.get_element_by_id("x").unwrap();
        let id = SelectorList::parse("#x").unwrap().matching_specificity(&d, x).unwrap();
        let class = SelectorList::parse("div.w.one").unwrap().matching_specificity(&d, x).unwrap();
        assert!(id > class);
    }
}
