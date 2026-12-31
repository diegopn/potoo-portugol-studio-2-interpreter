mod declarations;
mod expressions;
mod statements;

use std::{borrow::Cow, mem::discriminant};

use crate::{
    Diagnostic, DiagnosticKind, ast::*, language_info::is_reserved_word, lexer::Token,
    lexer::TokenKind,
};

const MAX_STATEMENT_NESTING: usize = 128;
const MAX_EXPRESSION_NESTING: usize = 128;

pub struct Parser<'a> {
    tokens: Cow<'a, [Token]>,
    pub(super) current: usize,
    pub(super) statement_depth: usize,
    pub(super) expression_depth: usize,
    debug_closers: Option<usize>,
}

// Parse an include with the same rules used by the program parser.
pub(crate) fn editor_include(tokens: &[Token]) -> Option<(Library, usize)> {
    let mut parser = Parser::new(tokens);
    if !parser.check_word("inclua") {
        return None;
    }
    let library = parser.include().ok()?;
    Some((library, parser.current))
}

impl<'a> Parser<'a> {
    pub fn new(tokens: impl Into<Cow<'a, [Token]>>) -> Self {
        Self {
            tokens: tokens.into(),
            current: 0,
            statement_depth: 0,
            expression_depth: 0,
            debug_closers: None,
        }
    }

    pub fn parse(&mut self) -> Result<Program, Vec<Diagnostic>> {
        self.skip_terminators();
        self.consume_word("programa", "o programa deve começar com 'programa'")?;
        self.skip_newlines();
        self.consume(TokenKind::LeftBrace, "esperado '{' após 'programa'")?;

        let mut libraries = Vec::new();
        let mut functions = Vec::new();
        let mut statements = Vec::new();
        let mut program_content_started = false;
        while !self.check(&TokenKind::RightBrace) && !self.is_at_end() {
            if self.check_word("inclua") {
                if program_content_started {
                    return Err(
                        self.error("as bibliotecas devem ser incluídas antes das declarações")
                    );
                }
                libraries.push(self.include()?);
            } else if self.check_word("funcao") {
                program_content_started = true;
                functions.push(self.function()?);
            } else if self.check_word("const") || self.is_type() {
                program_content_started = true;
                let is_constant = self.matches_word("const");
                statements.push(self.variable_declaration(is_constant)?);
            } else {
                return Err(self.error("esperada uma função ou declaração no programa"));
            }
        }
        self.consume_debug_brace("esperado '}' para fechar o programa", true)?;
        self.skip_newlines();
        if !self.is_at_end() {
            return Err(self.error("há código depois do fim do programa"));
        }
        Ok(Program {
            libraries,
            functions,
            statements,
        })
    }

    fn is_type(&self) -> bool {
        matches!(&self.peek().kind, TokenKind::Identifier(name) if is_type_name(name))
    }

    fn consume_identifier(&mut self, message: &str) -> Result<String, Vec<Diagnostic>> {
        let token = self.advance().clone();
        match token.kind {
            TokenKind::Identifier(name) if !is_reserved_word(&name) => Ok(name),
            _ => Err(self.error_at(&token, message)),
        }
    }

    fn consume_word(&mut self, word: &str, message: &str) -> Result<(), Vec<Diagnostic>> {
        if self.matches_word(word) {
            Ok(())
        } else {
            Err(self.error(message))
        }
    }

    fn consume_debug_brace(&mut self, message: &str, allow: bool) -> Result<(), Vec<Diagnostic>> {
        if allow
            && self.is_at_end()
            && let Some(count) = &mut self.debug_closers
        {
            *count += 1;
            return Ok(());
        }
        self.consume(TokenKind::RightBrace, message)
    }

    pub(super) fn complete_debug_prefix(source: &str) -> Option<String> {
        let mut parser = Self::new(crate::lexer::scan(source).ok()?);
        parser.debug_closers = Some(0);
        parser.parse().ok()?;
        let count = parser.debug_closers?;
        let completed = if count == 0 {
            source.to_owned()
        } else {
            format!("{source}\n{}", vec!["}"; count].join("\n"))
        };
        crate::parse(&completed).ok()?;
        Some(completed)
    }

    fn consume(&mut self, kind: TokenKind, message: &str) -> Result<(), Vec<Diagnostic>> {
        if self.matches(&kind) {
            Ok(())
        } else {
            Err(self.error(message))
        }
    }

    fn consume_statement_end(&mut self) -> Result<(), Vec<Diagnostic>> {
        Ok(())
    }

    fn at_statement_end(&self) -> bool {
        !self.is_expression_start()
    }

    fn is_expression_start(&self) -> bool {
        match &self.peek().kind {
            TokenKind::Integer(_)
            | TokenKind::Real(_)
            | TokenKind::String(_)
            | TokenKind::Character(_)
            | TokenKind::Utf16Character(_)
            | TokenKind::Utf16String(_)
            | TokenKind::LeftParen
            | TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::PlusPlus
            | TokenKind::MinusMinus
            | TokenKind::BitNot => true,
            TokenKind::Identifier(word) => {
                !is_reserved_word(word) || matches!(word.as_str(), "verdadeiro" | "falso" | "nao")
            }
            _ => false,
        }
    }

    fn skip_terminators(&mut self) {
        self.skip_newlines();
    }

    fn skip_newlines(&mut self) {
        while self.check(&TokenKind::Newline) {
            self.advance();
        }
    }

    fn check_word(&self, word: &str) -> bool {
        matches!(&self.peek().kind, TokenKind::Identifier(value) if value == word)
    }

    fn matches_word(&mut self, word: &str) -> bool {
        if self.check_word(word) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn check(&self, kind: &TokenKind) -> bool {
        discriminant(&self.peek().kind) == discriminant(kind)
    }

    fn matches(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn is_at_end(&self) -> bool {
        self.check(&TokenKind::Eof)
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.current]
    }

    fn previous(&self) -> &Token {
        &self.tokens[self.current - 1]
    }

    fn advance(&mut self) -> &Token {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.previous()
    }

    fn error(&self, message: &str) -> Vec<Diagnostic> {
        let token = self.peek();
        self.error_at(token, message)
    }

    fn error_at(&self, token: &Token, message: &str) -> Vec<Diagnostic> {
        vec![Diagnostic::new(
            DiagnosticKind::Syntax,
            message,
            token.line,
            token.column,
        )]
    }
}

pub(crate) fn is_type_name(name: &str) -> bool {
    matches!(
        name,
        "inteiro" | "real" | "logico" | "caracter" | "cadeia" | "vazio"
    )
}
