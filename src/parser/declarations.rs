use super::*;

impl Parser<'_> {
    pub(super) fn function(&mut self) -> Result<Function, Vec<Diagnostic>> {
        let start = self.advance().clone();
        let return_type = if self.matches_word("vazio") {
            None
        } else if self.is_type() {
            Some(self.parse_type()?)
        } else {
            None
        };
        let name = self.consume_identifier("esperado o nome da função")?;
        self.consume(TokenKind::LeftParen, "esperado '(' após o nome da função")?;
        self.skip_newlines();
        let mut parameters = Vec::new();
        if !self.check(&TokenKind::RightParen) {
            loop {
                let ty = self.parse_type()?;
                let by_reference = self.matches(&TokenKind::Ampersand);
                let name = self.consume_identifier("esperado o nome do parâmetro")?;
                let mut dimensions = 0;
                while self.matches(&TokenKind::LeftBracket) {
                    self.consume(
                        TokenKind::RightBracket,
                        "parâmetros vetoriais exigem dimensões vazias",
                    )?;
                    dimensions += 1;
                    if dimensions > 2 {
                        return Err(self.error("vetores podem ter no máximo duas dimensões"));
                    }
                }
                parameters.push(Parameter {
                    ty,
                    name,
                    by_reference,
                    dimensions,
                });
                self.skip_newlines();
                if !self.matches(&TokenKind::Comma) {
                    break;
                }
                self.skip_newlines();
            }
        }
        self.consume(TokenKind::RightParen, "esperado ')' após os parâmetros")?;
        let body_token = self.peek().clone();
        if !self.matches(&TokenKind::LeftBrace) {
            return Err(self.error("o corpo da função deve ser delimitado por chaves"));
        }
        let body = self.block_statement(body_token, name == crate::ENTRY_POINT)?;
        Ok(Function {
            name,
            return_type,
            parameters,
            body,
            line: start.line,
            column: start.column,
        })
    }

    pub(super) fn include(&mut self) -> Result<Library, Vec<Diagnostic>> {
        self.advance();
        self.consume_word("biblioteca", "esperado 'biblioteca' após 'inclua'")?;
        let name = self.consume_identifier("esperado o nome da biblioteca")?;
        let alias = if self.matches(&TokenKind::Arrow) {
            Some(self.consume_identifier("esperado um apelido para a biblioteca")?)
        } else {
            None
        };
        Ok(Library { name, alias })
    }

    pub(super) fn variable_declaration(
        &mut self,
        is_constant: bool,
    ) -> Result<Statement, Vec<Diagnostic>> {
        let token = self.peek().clone();
        let ty = self.parse_type()?;
        let mut variables = Vec::new();
        loop {
            let name = self.consume_identifier("esperado o nome da variável")?;
            let mut dimensions = Vec::new();
            while self.matches(&TokenKind::LeftBracket) {
                if dimensions.len() == 2 {
                    return Err(self.error("vetores podem ter no máximo duas dimensões"));
                }
                self.skip_newlines();
                if self.matches(&TokenKind::RightBracket) {
                    dimensions.push(None);
                    continue;
                }
                dimensions.push(Some(self.expression(0)?));
                self.consume(
                    TokenKind::RightBracket,
                    "esperado ']' após o tamanho do vetor",
                )?;
            }
            let initializer = if self.matches(&TokenKind::Equal) {
                Some(match dimensions.len() {
                    0 => self.expression(0)?,
                    1 => self.array_initializer()?,
                    2 => self.matrix_initializer()?,
                    _ => unreachable!("array dimensions checked above"),
                })
            } else {
                None
            };
            variables.push(Variable {
                ty,
                name,
                is_constant,
                dimensions,
                initializer,
            });
            if !self.matches(&TokenKind::Comma) {
                break;
            }
        }
        Ok(Statement {
            kind: StatementKind::Variables(variables),
            line: token.line,
            column: token.column,
        })
    }

    fn array_initializer(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        let token = self.peek().clone();
        self.consume(
            TokenKind::LeftBrace,
            "esperado '{' para inicializar um vetor",
        )?;
        let mut values = Vec::new();
        if !self.check(&TokenKind::RightBrace) {
            loop {
                values.push(self.assignment_or_expression()?);
                if !self.matches(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.consume(
            TokenKind::RightBrace,
            "esperado '}' após os valores do vetor",
        )?;
        Ok(Expression {
            kind: ExpressionKind::ArrayLiteral(values),
            line: token.line,
            column: token.column,
        })
    }

    fn matrix_initializer(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        let token = self.peek().clone();
        self.consume(
            TokenKind::LeftBrace,
            "esperado '{' para inicializar uma matriz",
        )?;
        let mut rows = Vec::new();
        loop {
            rows.push(self.array_initializer()?);
            if !self.matches(&TokenKind::Comma) {
                break;
            }
        }
        self.consume(
            TokenKind::RightBrace,
            "esperado '}' após as linhas da matriz",
        )?;
        Ok(Expression {
            kind: ExpressionKind::ArrayLiteral(rows),
            line: token.line,
            column: token.column,
        })
    }

    pub(super) fn parse_type(&mut self) -> Result<Type, Vec<Diagnostic>> {
        let token = self.advance().clone();
        match token.kind {
            TokenKind::Identifier(ref name) => match name.as_str() {
                "inteiro" => Ok(Type::Integer),
                "real" => Ok(Type::Real),
                "logico" => Ok(Type::Logical),
                "caracter" => Ok(Type::Character),
                "cadeia" => Ok(Type::String),
                "vazio" => Ok(Type::Void),
                _ => Err(self.error_at(&token, "tipo de variável desconhecido")),
            },
            _ => Err(self.error_at(&token, "esperado o tipo da variável")),
        }
    }
}
