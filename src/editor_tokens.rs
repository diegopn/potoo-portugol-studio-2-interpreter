use std::ops::Range;

/// A native lexical token for source highlighting. Ranges count Unicode characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorToken {
    pub range: Range<usize>,
    pub kind: EditorTokenKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTokenKind {
    Keyword,
    Number,
    Identifier,
}

// Native lexers store byte offsets. Convert them in source order in one pass.
fn collect(
    source: &str,
    cancelled: &dyn Fn() -> bool,
    tokens: impl IntoIterator<Item = (Range<usize>, EditorTokenKind)>,
) -> Option<Vec<EditorToken>> {
    let (mut byte, mut character) = (0, 0);
    let mut result = Vec::new();
    for (range, kind) in tokens {
        if cancelled() {
            return None;
        }
        character += source.get(byte..range.start)?.chars().count();
        let start = character;
        character += source.get(range.clone())?.chars().count();
        byte = range.end;
        result.push(EditorToken {
            range: start..character,
            kind,
        });
    }
    (!cancelled()).then_some(result)
}

/// Returns native keywords and numbers, including from incomplete source.
/// Comments and literals are omitted. Cancellation returns None.
pub fn editor_tokens(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<EditorToken>> {
    use crate::lexer::{TokenKind as T, lex_for_highlight};
    let tokens = lex_for_highlight(source, cancelled)?;
    collect(
        source,
        cancelled,
        tokens.into_iter().filter_map(|token| {
            let kind = match &token.kind {
                T::Identifier(word)
                    if crate::language_info::is_reserved_word(word)
                        || word == crate::ENTRY_POINT =>
                {
                    EditorTokenKind::Keyword
                }
                T::Identifier(word) if !word.is_empty() => EditorTokenKind::Identifier,
                T::Integer(_) | T::Real(_) => EditorTokenKind::Number,
                _ => return None,
            };
            Some((token.range, kind))
        }),
    )
}
