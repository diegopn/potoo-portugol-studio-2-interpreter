use crate::{Diagnostic, DiagnosticKind};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Identifier(String),
    Integer(i64),
    Real(f64),
    String(String),
    Character(char),
    Utf16Character(u16),
    Utf16String(Vec<u16>),
    Newline,
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,
    Comma,
    Dot,
    Colon,
    Semicolon,
    Ampersand,
    Pipe,
    Caret,
    BitNot,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    PlusPlus,
    MinusMinus,
    Arrow,
    PlusEqual,
    MinusEqual,
    StarEqual,
    SlashEqual,
    Equal,
    EqualEqual,
    BangEqual,
    Less,
    LessEqual,
    ShiftLeft,
    Greater,
    GreaterEqual,
    ShiftRight,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
    pub(crate) range: Range<usize>,
}

struct Scanner<'a> {
    source: &'a str,
    current: usize,
    line: usize,
    column: usize,
    token_line: usize,
    token_column: usize,
    token_start: usize,
    tokens: Vec<Token>,
    collect_tokens: bool,
    regions: Option<crate::editor::EditorRegions<'a>>,
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            current: 0,
            line: 1,
            column: 1,
            token_line: 1,
            token_column: 1,
            token_start: 0,
            tokens: Vec::new(),
            collect_tokens: true,
            regions: None,
        }
    }

    fn cancelled(&self) -> bool {
        self.regions
            .as_ref()
            .is_some_and(|regions| regions.cancelled())
    }

    fn record_region(&mut self, start: usize, literal: bool, closed: bool) {
        if let Some(regions) = &mut self.regions {
            regions.record(start, self.current, literal, closed);
        }
    }

    fn scan(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        while !self.is_at_end() {
            if self.cancelled() {
                return Err(Vec::new());
            }
            if matches!(self.peek(), Some(' ' | '\t' | '\r')) {
                self.skip_horizontal_whitespace();
                continue;
            }
            self.token_line = self.line;
            self.token_column = self.column;
            self.token_start = self.current;
            let character = self.advance();
            match character {
                '\n' => {}
                '(' => self.push(TokenKind::LeftParen),
                ')' => self.push(TokenKind::RightParen),
                '{' => self.push(TokenKind::LeftBrace),
                '}' => self.push(TokenKind::RightBrace),
                '[' => self.push(TokenKind::LeftBracket),
                ']' => self.push(TokenKind::RightBracket),
                ',' => self.push(TokenKind::Comma),
                '.' if self.peek().is_some_and(|next| next.is_ascii_digit()) => self.number('.')?,
                '.' => self.push(TokenKind::Dot),
                ':' => self.push(TokenKind::Colon),
                ';' => self.push(TokenKind::Semicolon),
                '&' => self.push(TokenKind::Ampersand),
                '|' => self.push(TokenKind::Pipe),
                '^' => self.push(TokenKind::Caret),
                '~' => self.push(TokenKind::BitNot),
                '+' => {
                    let kind = if self.matches('+') {
                        TokenKind::PlusPlus
                    } else if self.matches('=') {
                        TokenKind::PlusEqual
                    } else {
                        TokenKind::Plus
                    };
                    self.push(kind);
                }
                '-' => {
                    let kind = if self.matches('-') {
                        if self.matches('>') {
                            TokenKind::Arrow
                        } else {
                            TokenKind::MinusMinus
                        }
                    } else if self.matches('=') {
                        TokenKind::MinusEqual
                    } else {
                        TokenKind::Minus
                    };
                    self.push(kind);
                }
                '*' => {
                    let kind = if self.matches('=') {
                        TokenKind::StarEqual
                    } else {
                        TokenKind::Star
                    };
                    self.push(kind);
                }
                '/' => {
                    let start = self.current - 1;
                    if self.matches('/') {
                        while self.peek() != Some('\n') && !self.is_at_end() && !self.cancelled() {
                            self.advance();
                        }
                        self.record_region(start, false, false);
                    } else if self.matches('*') {
                        let result = self.block_comment();
                        self.record_region(start, false, result.is_ok());
                        result?;
                    } else {
                        let kind = if self.matches('=') {
                            TokenKind::SlashEqual
                        } else {
                            TokenKind::Slash
                        };
                        self.push(kind);
                    }
                }
                '%' => self.push(TokenKind::Percent),
                '\\' => return Err(self.error("caractere inesperado '\\\\'")),
                '=' => {
                    let kind = if self.matches('=') {
                        TokenKind::EqualEqual
                    } else {
                        TokenKind::Equal
                    };
                    self.push(kind);
                }
                '!' if self.matches('=') => self.push(TokenKind::BangEqual),
                '!' => return Err(self.error("caractere inesperado '!'")),
                '<' => {
                    let kind = if self.matches('=') {
                        TokenKind::LessEqual
                    } else if self.matches('<') {
                        TokenKind::ShiftLeft
                    } else {
                        TokenKind::Less
                    };
                    self.push(kind);
                }
                '>' => {
                    let kind = if self.matches('=') {
                        TokenKind::GreaterEqual
                    } else if self.matches('>') {
                        TokenKind::ShiftRight
                    } else {
                        TokenKind::Greater
                    };
                    self.push(kind);
                }
                '"' | '\'' => {
                    let start = self.current - 1;
                    let result = if character == '"' {
                        self.string_literal()
                    } else {
                        self.character_literal()
                    };
                    let mut closed = result.is_ok();
                    if result.is_err() && self.regions.is_some() {
                        while self
                            .peek()
                            .is_some_and(|c| character == '"' || (c != '\n' && c != '\r'))
                            && !self.cancelled()
                        {
                            let next = self.advance();
                            if next == character {
                                closed = true;
                                break;
                            }
                            if next == '\\' && !self.is_at_end() {
                                self.advance();
                            }
                        }
                    }
                    self.record_region(start, true, closed);
                    result?;
                }
                character if character.is_ascii_digit() => self.number(character)?,
                character if is_identifier_start(character) => self.identifier(),
                character => {
                    return Err(vec![Diagnostic::new(
                        DiagnosticKind::Lexical,
                        format!("caractere inesperado '{character}'"),
                        self.token_line,
                        self.token_column,
                    )]);
                }
            }
        }
        self.token_start = self.current;
        self.token_line = self.line;
        self.token_column = self.column;
        self.push(TokenKind::Eof);
        Ok(std::mem::take(&mut self.tokens))
    }

    fn identifier(&mut self) {
        while self.peek().is_some_and(is_identifier_continue) && !self.cancelled() {
            self.advance();
        }
        if self.collect_tokens {
            self.push(TokenKind::Identifier(
                self.source[self.token_start..self.current].to_owned(),
            ));
        }
    }

    fn number(&mut self, first: char) -> Result<(), Vec<Diagnostic>> {
        if first == '0'
            && self
                .peek()
                .is_some_and(|character| matches!(character, 'x' | 'X'))
        {
            self.advance();
            let digits_start = self.current;
            while self
                .peek()
                .is_some_and(|character| character.is_ascii_hexdigit())
            {
                self.advance();
            }
            let digits = &self.source[digits_start..self.current];
            if digits.is_empty() {
                return Err(self.error("literal hexadecimal inválido"));
            }
            if digits.len() > 6 {
                return Err(self.error("literal hexadecimal inválido"));
            }
            let value = i64::from_str_radix(digits, 16).map_err(|_| {
                vec![Diagnostic::new(
                    DiagnosticKind::Lexical,
                    "literal inteiro fora do limite",
                    self.token_line,
                    self.token_column,
                )]
            })?;
            self.push(TokenKind::Integer(value));
            return Ok(());
        }
        let starts_with_decimal = first == '.';
        while self
            .peek()
            .is_some_and(|character| character.is_ascii_digit())
        {
            self.advance();
        }

        if !starts_with_decimal && self.peek() == Some('.') {
            self.advance();
            while self
                .peek()
                .is_some_and(|character| character.is_ascii_digit())
            {
                self.advance();
            }
        }
        let value = &self.source[self.token_start..self.current];
        if starts_with_decimal || value.contains('.') {
            let number = value.parse::<f64>().map_err(|_| {
                vec![Diagnostic::new(
                    DiagnosticKind::Lexical,
                    "número real inválido",
                    self.token_line,
                    self.token_column,
                )]
            })?;
            self.push(TokenKind::Real(number));
        } else {
            let number = value.parse::<i32>().map_err(|_| {
                vec![Diagnostic::new(
                    DiagnosticKind::Lexical,
                    "número inteiro fora do limite",
                    self.token_line,
                    self.token_column,
                )]
            })?;
            self.push(TokenKind::Integer(i64::from(number)));
        }
        Ok(())
    }

    fn string_literal(&mut self) -> Result<(), Vec<Diagnostic>> {
        let mut units = Vec::new();
        while let Some(character) = self.peek() {
            if self.cancelled() {
                return Err(Vec::new());
            }
            if character == '"' {
                self.advance();
                let token = match String::from_utf16(&units) {
                    Ok(text) => TokenKind::String(text),
                    Err(_) => TokenKind::Utf16String(units),
                };
                self.push(token);
                return Ok(());
            }
            if character == '\\' {
                self.advance();
                match self.peek() {
                    Some('b' | 'f' | 'n' | 'r' | 't' | '\\' | '"' | '\'' | 'u' | '0'..='7') => {
                        units.push(self.escape_code_unit()?);
                    }
                    Some(_) => {
                        // The reference grammar keeps unknown string escapes literally.
                        units.push(b'\\' as u16);
                        units.extend(self.advance().encode_utf16(&mut [0; 2]).iter().copied());
                    }
                    None => return Err(self.error("sequência de escape incompleta")),
                }
            } else {
                units.extend(self.advance().encode_utf16(&mut [0; 2]).iter().copied());
            }
        }
        Err(self.error("texto não terminado"))
    }

    fn character_literal(&mut self) -> Result<(), Vec<Diagnostic>> {
        let token = match self.peek() {
            Some('\\') if self.peek_next() == Some('\'') && self.peek_third() != Some('\'') => {
                TokenKind::Character(self.advance())
            }
            Some('\\') => {
                self.advance();
                let unit = self.escape_code_unit()?;
                if (0xD800..=0xDBFF).contains(&unit)
                    && self.peek() == Some('\\')
                    && self.peek_next() == Some('u')
                {
                    self.advance();
                    self.advance();
                    let low = self.unicode_code_unit()? as u16;
                    let character = char::decode_utf16([unit, low])
                        .next()
                        .and_then(Result::ok)
                        .filter(|_| (0xDC00..=0xDFFF).contains(&low))
                        .ok_or_else(|| {
                            self.error("literal de caracter deve conter um caractere")
                        })?;
                    TokenKind::Character(character)
                } else if (0xD800..=0xDFFF).contains(&unit) {
                    TokenKind::Utf16Character(unit)
                } else {
                    TokenKind::Character(char::from_u32(u32::from(unit)).unwrap())
                }
            }
            None => return Err(self.error("caractere não terminado")),
            Some(_) => TokenKind::Character(self.advance()),
        };
        if !self.matches('\'') {
            return Err(self.error("literal de caracter deve conter um caractere"));
        }
        self.push(token);
        Ok(())
    }

    fn escape_code_unit(&mut self) -> Result<u16, Vec<Diagnostic>> {
        if self.is_at_end() {
            return Err(self.error("sequência de escape incompleta"));
        }
        match self.advance() {
            'b' => Ok(8),
            'f' => Ok(12),
            'n' => Ok(10),
            'r' => Ok(13),
            't' => Ok(9),
            '\\' => Ok(b'\\' as u16),
            '"' => Ok(b'"' as u16),
            '\'' => Ok(b'\'' as u16),
            'u' => self.unicode_code_unit().map(|unit| unit as u16),
            first @ '0'..='7' => {
                let mut value = first as u16 - '0' as u16;
                let maximum_digits = if first <= '3' { 3 } else { 2 };
                let mut digits = 1;
                while digits < maximum_digits
                    && self
                        .peek()
                        .is_some_and(|character| matches!(character, '0'..='7'))
                {
                    value = value * 8 + (self.advance() as u16 - '0' as u16);
                    digits += 1;
                }
                Ok(value)
            }
            character => Err(self.error(format!("sequência de escape inválida '\\{character}'"))),
        }
    }

    fn unicode_code_unit(&mut self) -> Result<u32, Vec<Diagnostic>> {
        let mut digits = String::with_capacity(4);
        for _ in 0..4 {
            let Some(character) = self.peek() else {
                return Err(self.error("sequência Unicode incompleta"));
            };
            if !character.is_ascii_hexdigit() {
                return Err(self.error("sequência Unicode inválida"));
            }
            digits.push(self.advance());
        }
        u32::from_str_radix(&digits, 16).map_err(|_| self.error("sequência Unicode inválida"))
    }

    fn block_comment(&mut self) -> Result<(), Vec<Diagnostic>> {
        while !self.is_at_end() && !self.cancelled() {
            if self.peek() == Some('*') && self.peek_next() == Some('/') {
                self.advance();
                self.advance();
                return Ok(());
            }
            self.advance();
        }
        Err(self.error("comentário de bloco não terminado"))
    }

    fn error(&self, message: impl Into<String>) -> Vec<Diagnostic> {
        vec![Diagnostic::new(
            DiagnosticKind::Lexical,
            message,
            self.token_line,
            self.token_column,
        )]
    }

    fn push(&mut self, kind: TokenKind) {
        if !self.collect_tokens {
            return;
        }
        self.tokens.push(Token {
            kind,
            line: self.token_line,
            column: self.token_column,
            range: self.token_start..self.current,
        });
    }

    fn skip_horizontal_whitespace(&mut self) {
        let remaining = &self.source[self.current..];
        let skipped = remaining
            .bytes()
            .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\r'))
            .count();
        self.current += skipped;
        self.column += skipped;
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.source.len()
    }

    fn advance(&mut self) -> char {
        let character = self
            .peek()
            .expect("advance is called only before the end of the source");
        self.current += character.len_utf8();
        if character == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        character
    }

    fn peek(&self) -> Option<char> {
        self.source.get(self.current..)?.chars().next()
    }

    fn peek_next(&self) -> Option<char> {
        self.source.get(self.current..)?.chars().nth(1)
    }

    fn peek_third(&self) -> Option<char> {
        self.source.get(self.current..)?.chars().nth(2)
    }

    fn matches(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.advance();
            true
        } else {
            false
        }
    }
}

/// Retains native tokens across lexical errors for highlighting.
pub(crate) fn lex_for_highlight(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<Token>> {
    let mut scanner = Scanner::new(source);
    scanner.regions = Some(crate::editor::EditorRegions::new(cancelled));
    loop {
        if scanner.cancelled() {
            return None;
        }
        match scanner.scan() {
            Ok(tokens) => return (!cancelled()).then_some(tokens),
            Err(_) if scanner.cancelled() => return None,
            Err(_) => {
                if scanner.current == scanner.token_start && !scanner.is_at_end() {
                    scanner.advance();
                }
                if !source[scanner.token_start..].starts_with("/*") {
                    scanner.push(TokenKind::Identifier(String::new()));
                }
            }
        }
    }
}

/// Retains invalid tokens for editor range selection without changing strict lexing.
pub(crate) fn lex_for_editor(source: &str) -> Vec<Token> {
    let mut scanner = Scanner::new(source);
    scanner.regions = Some(crate::editor::EditorRegions::new(&|| false));
    loop {
        match scanner.scan() {
            Ok(tokens) => return tokens,
            Err(_) => {
                if scanner.current == scanner.token_start && !scanner.is_at_end() {
                    scanner.advance();
                }
                if !source[scanner.token_start..].starts_with("/*") {
                    scanner.push(TokenKind::Identifier(String::new()));
                }
            }
        }
    }
}

pub(crate) fn editor_regions(
    source: &str,
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<crate::SourceRegion>> {
    let mut scanner = Scanner::new(source);
    scanner.collect_tokens = false;
    scanner.regions = Some(crate::editor::EditorRegions::new(cancelled));
    while !scanner.is_at_end() && !scanner.cancelled() {
        let before = scanner.current;
        if scanner.scan().is_ok() {
            break;
        }
        if scanner.current == before && !scanner.is_at_end() {
            scanner.advance();
        }
        scanner.tokens.clear();
    }
    scanner.regions?.finish(source)
}

pub fn scan(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    Scanner::new(source).scan()
}

fn is_identifier_start(character: char) -> bool {
    character == '_' || character.is_ascii_alphabetic()
}

fn is_identifier_continue(character: char) -> bool {
    character == '_' || character.is_ascii_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::{TokenKind, scan};

    #[test]
    fn unicode_source_keeps_scalar_columns() {
        let tokens = scan("\"ação\"").expect("the source should tokenize");

        assert!(matches!(&tokens[0].kind, TokenKind::String(text) if text == "ação"));
        assert_eq!(tokens.last().expect("EOF token should exist").column, 7);
    }
}
