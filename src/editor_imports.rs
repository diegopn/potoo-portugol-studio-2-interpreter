use crate::ast::Library;
use crate::lexer::{Token, TokenKind as T, lex_for_highlight};

/// The library name being typed after an include directive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLibraryContext {
    /// Character offset where the library name begins.
    pub start: usize,
    pub prefix: String,
}

fn before_cursor(source: &str, cursor: usize) -> Option<&str> {
    let byte = source
        .char_indices()
        .map(|(byte, _)| byte)
        .chain(std::iter::once(source.len()))
        .nth(cursor)?;
    source.get(..byte)
}

// Only top-level includes before declarations are valid in a program.
fn imports(tokens: &[Token]) -> Vec<(Library, usize, usize)> {
    let mut result = Vec::new();
    let mut index = 0;
    // A standalone include is also useful in an incomplete editor fragment.
    let mut depth = usize::from(matches!(tokens.first().map(|token| &token.kind),
        Some(T::Identifier(word)) if word == "inclua"));
    while index < tokens.len() {
        let token = &tokens[index];
        match &token.kind {
            T::LeftBrace => depth += 1,
            T::RightBrace => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            T::Identifier(word) if depth == 1 && word == "inclua" => {
                let Some((library, consumed)) = crate::parser::editor_include(&tokens[index..])
                else {
                    break;
                };
                result.push((library, index, consumed));
                index += consumed;
                continue;
            }
            T::Identifier(_) if depth == 1 => break,
            _ if depth == 1 => break,
            _ => {}
        }
        index += 1;
    }
    result
}

/// Returns the native include-name completion context at a character offset.
pub fn editor_library_context(source: &str, cursor: usize) -> Option<EditorLibraryContext> {
    if !source.contains("inclua") {
        return None;
    }
    let before = before_cursor(source, cursor)?;
    let empty_prefix = before.chars().next_back().is_some_and(char::is_whitespace);
    let synthetic = empty_prefix.then(|| format!("{before}__editor_library__"));
    let candidate = synthetic.as_deref().unwrap_or(before);
    let tokens = lex_for_highlight(candidate, &|| false)?;
    let (library, index, consumed) = imports(&tokens).pop()?;
    if library.alias.is_some() || consumed != 3 {
        return None;
    }
    let name = tokens.get(index + 2)?;
    if empty_prefix {
        if library.name != "__editor_library__" {
            return None;
        }
        return Some(EditorLibraryContext {
            start: cursor,
            prefix: String::new(),
        });
    }
    if name.range.end != before.len() {
        return None;
    }
    let prefix = before.get(name.range.clone())?.to_owned();
    let start = before.get(..name.range.start)?.chars().count();
    Some(EditorLibraryContext { start, prefix })
}

/// Resolves a library name or alias using the same case rules as the interpreter.
pub fn editor_library_members(source: &str, cursor: usize, owner: &str) -> &'static [&'static str] {
    if !source.contains("inclua") {
        return &[];
    }
    let Some(before) = before_cursor(source, cursor) else {
        return &[];
    };
    let Some(tokens) = lex_for_highlight(before, &|| false) else {
        return &[];
    };
    imports(&tokens)
        .into_iter()
        .find(|(library, _, _)| library.name == owner || library.alias.as_deref() == Some(owner))
        .map_or(&[], |(library, _, _)| {
            crate::catalog::library_members(&library.name)
        })
}
