use std::ops::Range;

fn position(source: &str, line: usize, column: usize) -> Option<usize> {
    if line == 0 || column == 0 {
        return None;
    }
    if source
        .char_indices()
        .any(|(index, c)| c == '\r' && source.as_bytes().get(index + 1) != Some(&b'\n'))
    {
        return None;
    }
    let (mut current_line, mut current_column) = (1, 1);
    let mut characters = source.char_indices().peekable();
    while let Some((byte, character)) = characters.next() {
        if (current_line, current_column) == (line, column) {
            return Some(byte);
        }
        if character == '\n' || character == '\r' {
            if character == '\r' && characters.peek().is_some_and(|(_, next)| *next == '\n') {
                characters.next();
            }
            current_line += 1;
            current_column = 1;
        } else {
            current_column += 1;
        }
    }
    ((current_line, current_column) == (line, column)).then_some(source.len())
}

fn select(source: &str, ranges: Vec<Range<usize>>, target: usize) -> Option<Range<usize>> {
    if let Some(range) = ranges.iter().find(|range| range.contains(&target)) {
        return Some(range.clone());
    }
    if let Some(range) = ranges.iter().find(|range| range.end == target) {
        return Some(range.clone());
    }
    if let Some(range) = ranges
        .iter()
        .find(|range| range.start > target && !source[target..range.start].contains(['\n', '\r']))
    {
        return Some(range.clone());
    }
    ranges
        .iter()
        .rev()
        .find(|range| range.end < target && !source[range.end..target].contains(['\n', '\r']))
        .cloned()
}

/// Returns the byte range of a statement at a one-based source position.
/// Native lexer tokens keep strings and comments opaque, including on invalid input.
/// Unbalanced parentheses or brackets make the range ambiguous.
pub fn statement_range(source: &str, line: usize, column: usize) -> Option<Range<usize>> {
    use crate::lexer::{TokenKind, lex_for_editor};
    let target = position(source, line, column)?;
    let mut ranges = Vec::new();
    let mut start = None;
    let mut end = 0;
    let (mut parentheses, mut brackets) = (0usize, 0usize);
    for token in lex_for_editor(source) {
        if matches!(token.kind, TokenKind::Eof) {
            break;
        }
        if start.is_some()
            && parentheses == 0
            && brackets == 0
            && source.get(end..token.range.start)?.contains('\n')
        {
            ranges.push(start.take()?..end);
        }
        start.get_or_insert(token.range.start);
        end = token.range.end;
        match token.kind {
            TokenKind::LeftParen => parentheses += 1,
            TokenKind::RightParen => parentheses = parentheses.saturating_sub(1),
            TokenKind::LeftBracket => brackets += 1,
            TokenKind::RightBracket => brackets = brackets.saturating_sub(1),
            _ => {}
        }
    }
    if parentheses != 0 || brackets != 0 {
        return None;
    }
    if let Some(start) = start {
        ranges.push(start..end);
    }
    select(source, ranges, target)
}

/// Selects a single simple statement for diagnostic recovery.
///
/// Structural statements and possible continuations are deliberately left
/// intact. The native lexer keeps comments and literals opaque.
pub fn recoverable_statement_range(
    source: &str,
    line: usize,
    column: usize,
) -> Option<Range<usize>> {
    use crate::lexer::{TokenKind as T, lex_for_editor};
    let target = position(source, line, column)?;
    let range = statement_range(source, line, column)?;
    if !range.contains(&target) && target != range.end {
        return None;
    }
    if source.get(range.clone())?.contains(['\n', '\r']) {
        return None;
    }
    let tokens = lex_for_editor(source);
    let mut selected = tokens.iter().filter(|token| {
        token.range.start >= range.start
            && token.range.end <= range.end
            && !matches!(token.kind, T::Eof)
    });
    let first = selected.next()?;
    // A block or a compound statement cannot be safely removed.
    if selected
        .clone()
        .any(|token| matches!(token.kind, T::LeftBrace | T::RightBrace | T::Semicolon))
    {
        return None;
    }
    let T::Identifier(name) = &first.kind else {
        return None;
    };
    // The editor lexer represents an isolated invalid character as an empty
    // identifier. Removing that single token cannot alter a surrounding block.
    if name.is_empty()
        && source.get(first.range.clone())?.chars().count() == 1
        && selected.clone().next().is_none()
    {
        return Some(range);
    }
    let is_declaration = crate::parser::is_type_name(name) || name == "const";
    let is_command = matches!(name.as_str(), "escreva" | "leia" | "retorne");
    let is_assignment = !crate::language_info::is_reserved_word(name)
        && selected
            .next()
            .is_some_and(|token| matches!(token.kind, T::Equal));
    if !is_declaration && !is_command && !is_assignment {
        return None;
    }
    // A missing operand may be diagnosed at the next statement.
    if target == range.start {
        let previous = tokens
            .iter()
            .rev()
            .find(|token| token.range.end <= range.start && !matches!(token.kind, T::Newline));
        if previous.is_some_and(|token| {
            token.line < first.line
                && matches!(
                    token.kind,
                    T::Equal
                        | T::Plus
                        | T::Minus
                        | T::Star
                        | T::Slash
                        | T::Percent
                        | T::Comma
                        | T::LeftParen
                        | T::LeftBracket
                        | T::Less
                        | T::Greater
                        | T::Ampersand
                        | T::Pipe
                        | T::PlusEqual
                        | T::MinusEqual
                        | T::StarEqual
                        | T::SlashEqual
                )
        }) {
            return None;
        }
    }
    Some(range)
}
