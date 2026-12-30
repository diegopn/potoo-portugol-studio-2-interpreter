use crate::ast::*;
use crate::lexer::{Token, TokenKind as T, lex_for_editor};

/// Original text used to explain a selected statement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorExpression {
    pub text: Option<String>,
    pub target: Option<String>,
    /// UTF-8 byte range of the first decimal integer literal in text, excluding its sign.
    pub integer_range: Option<std::ops::Range<usize>>,
}

fn integer_range(text: &str) -> Option<std::ops::Range<usize>> {
    lex_for_editor(text).into_iter().find_map(|token| {
        if !matches!(token.kind, T::Integer(_)) {
            return None;
        }
        let raw = text.get(token.range.clone())?;
        raw.parse::<i64>().ok()?;
        Some(token.range)
    })
}

fn slice(source: &str, tokens: &[Token]) -> Option<String> {
    let first = tokens.iter().find(|t| !matches!(t.kind, T::Newline))?;
    let last = tokens.iter().rfind(|t| !matches!(t.kind, T::Newline))?;
    let text = source.get(first.range.start..last.range.end)?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

// The parser has already validated the statement. These helpers select source
// ranges using its tokens, preserving the spelling and whitespace of expressions.
fn inside_parentheses(source: &str, tokens: &[Token]) -> Option<String> {
    let open = tokens.iter().position(|t| matches!(t.kind, T::LeftParen))?;
    let mut depth = 0usize;
    for (i, token) in tokens.iter().enumerate().skip(open) {
        match token.kind {
            T::LeftParen => depth += 1,
            T::RightParen => {
                depth -= 1;
                if depth == 0 {
                    return slice(source, &tokens[open + 1..i]);
                }
            }
            _ => {}
        }
    }
    None
}

fn statement_tokens(tokens: &[Token], line: usize, column: usize) -> Option<&[Token]> {
    let start = tokens
        .iter()
        .position(|t| (t.line, t.column) == (line, column))?;
    let mut depth = 0usize;
    let mut end = start;
    let is_header =
        matches!(&tokens[start].kind, T::Identifier(word) if word == "se" || word == "enquanto");
    for token in &tokens[start..] {
        if is_header && depth == 0 && matches!(token.kind, T::LeftBrace) {
            break;
        }
        // The lexer omits newline tokens. Multiline expressions need a source map.
        if token.line != line {
            if depth != 0 {
                return None;
            }
            break;
        }
        match token.kind {
            T::Newline | T::Semicolon | T::RightBrace | T::Eof if depth == 0 => break,
            T::LeftParen | T::LeftBracket | T::LeftBrace => depth += 1,
            T::RightParen | T::RightBracket | T::RightBrace => depth = depth.checked_sub(1)?,
            _ => {}
        }
        end += 1;
    }
    Some(&tokens[start..end])
}

fn assignment(source: &str, tokens: &[Token]) -> Option<EditorExpression> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match token.kind {
            T::LeftParen | T::LeftBracket | T::LeftBrace => depth += 1,
            T::RightParen | T::RightBracket | T::RightBrace => depth = depth.checked_sub(1)?,
            T::Equal | T::PlusEqual | T::MinusEqual | T::StarEqual | T::SlashEqual
                if depth == 0 =>
            {
                return Some(EditorExpression {
                    target: slice(source, &tokens[..index]),
                    text: slice(source, &tokens[index + 1..]),
                    integer_range: None,
                });
            }
            _ => {}
        }
    }
    None
}

/// Returns original text for a statement starting at a one-based position.
/// Invalid programs and unsupported constructs return None.
pub fn editor_expression(source: &str, line: usize, column: usize) -> Option<EditorExpression> {
    let program = crate::parse(source).ok()?;
    let mut statements: Vec<_> = program.statements.iter().collect();
    for function in &program.functions {
        statements.push(&function.body);
    }
    while let Some(statement) = statements.pop() {
        if (statement.line, statement.column) == (line, column) {
            let tokens = lex_for_editor(source);
            let tokens = statement_tokens(&tokens, line, column)?;
            let mut result = EditorExpression::default();
            match &statement.kind {
                StatementKind::If { .. } | StatementKind::While { .. } => {
                    result.text = inside_parentheses(source, tokens);
                }
                StatementKind::Expression(Expression {
                    kind: ExpressionKind::Assign { .. },
                    ..
                }) => {
                    result = assignment(source, tokens)?;
                }
                StatementKind::Expression(Expression {
                    kind: ExpressionKind::Call { callee, .. },
                    ..
                }) => {
                    let ExpressionKind::Variable(name) = &callee.kind else {
                        return None;
                    };
                    if name.eq_ignore_ascii_case("leia") {
                        result.target = inside_parentheses(source, tokens);
                    } else if name.eq_ignore_ascii_case("escreva")
                        || name.eq_ignore_ascii_case("escreval")
                    {
                        result.text = inside_parentheses(source, tokens);
                    } else {
                        return None;
                    }
                }
                StatementKind::Return(Some(_)) => result.text = slice(source, tokens.get(1..)?),
                _ => return None,
            }
            result.integer_range = result.text.as_deref().and_then(integer_range);
            return Some(result);
        }
        match &statement.kind {
            StatementKind::Block(body) => statements.extend(body),
            StatementKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                statements.push(then_branch);
                statements.extend(else_branch.iter().map(Box::as_ref));
            }
            StatementKind::While { body, .. } | StatementKind::DoWhile { body, .. } => {
                statements.push(body)
            }
            StatementKind::For {
                initializer, body, ..
            } => {
                statements.extend(initializer.iter().map(Box::as_ref));
                statements.push(body);
            }
            StatementKind::Switch { cases, .. } => {
                for case in cases {
                    statements.extend(&case.body);
                }
            }
            _ => {}
        }
    }
    None
}
