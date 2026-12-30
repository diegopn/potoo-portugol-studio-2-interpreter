use std::ops::Range;

/// A lexical region for source presentation. Ranges count Unicode characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRegion {
    pub range: Range<usize>,
    pub kind: SourceRegionKind,
    /// Whether the closing delimiter was present. Line comments are open.
    pub closed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRegionKind {
    Literal,
    Comment,
}

pub(crate) struct EditorRegions<'a> {
    cancelled: &'a dyn Fn() -> bool,
    regions: Vec<(Range<usize>, bool, bool)>,
}

impl<'a> EditorRegions<'a> {
    pub(crate) fn new(cancelled: &'a dyn Fn() -> bool) -> Self {
        Self {
            cancelled,
            regions: Vec::new(),
        }
    }

    pub(crate) fn cancelled(&self) -> bool {
        (self.cancelled)()
    }

    pub(crate) fn record(&mut self, start: usize, end: usize, literal: bool, closed: bool) {
        if start < end {
            self.regions.push((start..end, literal, closed));
        }
    }

    pub(crate) fn finish(self, source: &str) -> Option<Vec<SourceRegion>> {
        let (mut byte, mut character) = (0, 0);
        let mut result = Vec::with_capacity(self.regions.len());
        let cancelled = self.cancelled;
        for (range, literal, closed) in self.regions {
            if cancelled() {
                return None;
            }
            character += source[byte..range.start].chars().count();
            let start = character;
            character += source[range.clone()].chars().count();
            byte = range.end;
            result.push(SourceRegion {
                range: start..character,
                closed,
                kind: if literal {
                    SourceRegionKind::Literal
                } else {
                    SourceRegionKind::Comment
                },
            });
        }
        (!cancelled()).then_some(result)
    }
}
