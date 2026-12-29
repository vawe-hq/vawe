//! The boxes of part of a text node, as a DOM `Range` reads them.

use crate::{Rect, TextLayout};

/// One shaped cluster of a text box: usually one character.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextCluster {
    /// The bytes of `TextLayout::text` it draws.
    pub start: u32,
    pub end: u32,
    /// Its line, as an index into `TextLayout::line_rects`.
    pub line: u32,
    pub x: f32,
    pub w: f32,
}

/// The byte of `laid` where each UTF-16 unit of `source` starts, and the end. White space that collapsed away has no width there.
fn laid_offsets(source: &str, laid: &str) -> Vec<usize> {
    let mut at = 0;
    let mut out = Vec::with_capacity(source.len() + 1);
    for c in source.chars() {
        out.extend(std::iter::repeat_n(at, c.len_utf16()));
        let rest = &laid[at..];
        let same = |s: String| rest.starts_with(&s).then_some(s.len());
        at += if c.is_ascii_whitespace() {
            rest.chars().next().filter(char::is_ascii_whitespace).map_or(0, char::len_utf8)
        } else {
            same(c.to_string())
                .or_else(|| same(c.to_uppercase().collect()))
                .or_else(|| same(c.to_lowercase().collect()))
                .or_else(|| rest.chars().next().map(char::len_utf8))
                .unwrap_or(0)
        };
    }
    out.push(at);
    out
}

impl TextLayout {
    /// The box on each line of the UTF-16 units `from..to` of `source`, the text of the node. An empty part has a box of no width.
    pub fn part_rects(&self, source: &str, from: usize, to: usize) -> Vec<Rect> {
        let offsets = laid_offsets(source, &self.text);
        let last = offsets.len() - 1;
        let (from, to) = (offsets[from.min(last)] as u32, offsets[to.min(last)] as u32);
        if from >= to {
            let caret = self.clusters.iter().find(|c| c.start >= from).map(|c| (c.line, c.x));
            let caret = caret.or_else(|| self.clusters.last().map(|c| (c.line, c.x + c.w)));
            return caret.and_then(|(line, x)| self.on_line(line, x, x)).into_iter().collect();
        }
        let mut spans: Vec<(u32, f32, f32)> = Vec::new();
        for c in self.clusters.iter().filter(|c| c.start < to && c.end > from) {
            match spans.last_mut() {
                Some((line, left, right)) if *line == c.line => (*left, *right) = (left.min(c.x), right.max(c.x + c.w)),
                _ => spans.push((c.line, c.x, c.x + c.w)),
            }
        }
        spans.into_iter().filter_map(|(line, left, right)| self.on_line(line, left, right)).collect()
    }

    fn on_line(&self, line: u32, left: f32, right: f32) -> Option<Rect> {
        self.line_rects.get(line as usize).map(|r| Rect { x: left, w: right - left, ..*r })
    }
}

#[cfg(test)]
mod tests {
    use super::laid_offsets;

    #[test]
    fn collapsed_space_has_no_place_of_its_own() {
        assert_eq!(laid_offsets("  a \n b ", "a b"), [0, 0, 0, 1, 2, 2, 2, 3, 3]);
        assert_eq!(laid_offsets("a  b", "a  b"), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_transformed_letter_can_be_two() {
        assert_eq!(laid_offsets("stra\u{df}e", "STRASSE"), [0, 1, 2, 3, 4, 6, 7]);
        assert_eq!(laid_offsets("\u{1F600}b", "\u{1F600}b"), [0, 0, 4, 5]);
    }
}
