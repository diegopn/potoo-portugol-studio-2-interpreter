use super::*;

impl Parser<'_> {
    fn statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        if self.statement_depth >= MAX_STATEMENT_NESTING {
            return Err(self.error("programa excede o limite de blocos aninhados"));
        }
        self.statement_depth += 1;
        let result = self.statement_inner();
        self.statement_depth -= 1;
        result
    }

    fn statement_inner(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let token = self.peek().clone();
        if self.check_word("se") {
            self.advance();
            return self.if_statement(token);
        }
        if self.matches_word("enquanto") {
            let condition = self.condition()?;
            let body = self.block_or_statement(false)?;
            return Ok(Statement {
                kind: StatementKind::While {
                    condition,
                    body: Box::new(body),
                },
                line: token.line,
                column: token.column,
            });
        }
        if self.matches_word("faca") {
            let body = self.block_or_statement(false)?;
            self.skip_newlines();
            self.consume_word("enquanto", "esperado 'enquanto' após o bloco 'faca'")?;
            let condition = self.condition()?;
            return Ok(Statement {
                kind: StatementKind::DoWhile {
                    body: Box::new(body),
                    condition,
                },
                line: token.line,
                column: token.column,
            });
        }
        if self.matches_word("para") {
            return self.for_statement(token);
        }
        if self.matches_word("escolha") {
            return self.switch_statement(token);
        }
        if self.matches_word("retorne") {
            let value = if self.at_statement_end() {
                None
            } else {
                Some(self.expression(0)?)
            };
            return Ok(Statement {
                kind: StatementKind::Return(value),
                line: token.line,
                column: token.column,
            });
        }
        if self.matches_word("pare") {
            return Ok(Statement {
                kind: StatementKind::Break,
                line: token.line,
                column: token.column,
            });
        }
        if self.matches_word("const") {
            return self.variable_declaration(true);
        }
        if self.is_type() {
            return self.variable_declaration(false);
        }
        let expression = self.assignment_or_expression()?;
        Ok(Statement {
            kind: StatementKind::Expression(expression),
            line: token.line,
            column: token.column,
        })
    }

    pub(super) fn block_statement(
        &mut self,
        token: Token,
        allow_debug_close: bool,
    ) -> Result<Statement, Vec<Diagnostic>> {
        let mut statements = Vec::new();
        while !self.check(&TokenKind::RightBrace) && !self.is_at_end() {
            statements.push(self.statement()?);
        }
        self.consume_debug_brace("esperado '}' para fechar o bloco", allow_debug_close)?;
        Ok(Statement {
            kind: StatementKind::Block(statements),
            line: token.line,
            column: token.column,
        })
    }

    fn if_statement(&mut self, token: Token) -> Result<Statement, Vec<Diagnostic>> {
        let condition = self.condition()?;
        let then_branch = self.block_or_statement(true)?;
        let separator_position = self.current;
        self.skip_newlines();
        let else_branch = if self.matches_word("senao") {
            self.skip_newlines();
            if self.matches_word("se") {
                self.current -= 1;
                Some(Box::new(self.statement()?))
            } else {
                Some(Box::new(self.block_or_statement(true)?))
            }
        } else {
            self.current = separator_position;
            None
        };
        Ok(Statement {
            kind: StatementKind::If {
                condition,
                then_branch: Box::new(then_branch),
                else_branch,
            },
            line: token.line,
            column: token.column,
        })
    }

    fn for_statement(&mut self, token: Token) -> Result<Statement, Vec<Diagnostic>> {
        self.consume(TokenKind::LeftParen, "esperado '(' após 'para'")?;
        self.skip_newlines();
        let initializer = if self.matches(&TokenKind::Semicolon) {
            None
        } else {
            let initializer = if self.matches_word("const") {
                self.variable_declaration(true)?
            } else if self.is_type() {
                self.variable_declaration(false)?
            } else {
                let expression = self.assignment_or_expression()?;
                if !matches!(
                    expression.kind,
                    ExpressionKind::Variable(_)
                        | ExpressionKind::Assign {
                            operator: AssignmentOperator::Assign,
                            ..
                        }
                ) {
                    return Err(self.error("inicialização inválida no cabeçalho do 'para'"));
                }
                Statement {
                    kind: StatementKind::Expression(expression),
                    line: token.line,
                    column: token.column,
                }
            };
            self.consume(TokenKind::Semicolon, "esperado ';' após o início do 'para'")?;
            Some(Box::new(initializer))
        };

        self.skip_newlines();
        let condition = Some(self.expression(0)?);
        self.consume(
            TokenKind::Semicolon,
            "esperado ';' após a condição do 'para'",
        )?;

        self.skip_newlines();
        let increment = Some(self.assignment_or_expression()?);
        self.consume(
            TokenKind::RightParen,
            "esperado ')' após o cabeçalho do 'para'",
        )?;
        let body = self.block_or_statement(false)?;
        Ok(Statement {
            kind: StatementKind::For {
                initializer,
                condition,
                increment,
                body: Box::new(body),
            },
            line: token.line,
            column: token.column,
        })
    }

    fn switch_statement(&mut self, token: Token) -> Result<Statement, Vec<Diagnostic>> {
        let expression = self.condition()?;
        self.skip_newlines();
        self.consume(
            TokenKind::LeftBrace,
            "esperado '{' após a expressão de 'escolha'",
        )?;
        let mut cases = Vec::new();
        self.skip_terminators();
        while !self.check(&TokenKind::RightBrace) && !self.is_at_end() {
            self.consume_word("caso", "esperado 'caso' dentro de 'escolha'")?;
            self.skip_newlines();
            if self.matches_word("contrario") {
                self.consume_case_separator()?;
                cases.push(SwitchCase {
                    value: None,
                    body: self.case_body()?,
                });
            } else {
                let value = self.expression(0)?;
                self.consume_case_separator()?;
                let body = self.case_body()?;
                cases.push(SwitchCase {
                    value: Some(value),
                    body,
                });
            }
            self.skip_terminators();
        }
        self.consume(TokenKind::RightBrace, "esperado '}' para fechar 'escolha'")?;
        Ok(Statement {
            kind: StatementKind::Switch { expression, cases },
            line: token.line,
            column: token.column,
        })
    }

    fn case_body(&mut self) -> Result<Vec<Statement>, Vec<Diagnostic>> {
        if self.matches(&TokenKind::LeftBrace) {
            let mut statements = Vec::new();
            self.skip_terminators();
            while !self.check(&TokenKind::RightBrace) && !self.is_at_end() {
                statements.push(self.statement()?);
                self.consume_statement_end()?;
                self.skip_terminators();
            }
            self.consume(TokenKind::RightBrace, "esperado '}' para fechar o caso")?;
            self.skip_newlines();
            if self.matches_word("pare") {
                let token = self.previous();
                statements.push(Statement {
                    kind: StatementKind::Break,
                    line: token.line,
                    column: token.column,
                });
            }
            return Ok(statements);
        }

        let mut statements = Vec::new();
        self.skip_terminators();
        while !self.check(&TokenKind::RightBrace) && !self.is_at_end() && !self.check_word("caso") {
            statements.push(self.statement()?);
            self.consume_statement_end()?;
            self.skip_terminators();
        }
        Ok(statements)
    }

    fn consume_case_separator(&mut self) -> Result<(), Vec<Diagnostic>> {
        self.consume(TokenKind::Colon, "esperado ':' após o rótulo do caso")
    }

    fn condition(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        self.skip_newlines();
        self.consume(TokenKind::LeftParen, "esperado '(' antes da condição")?;
        self.skip_newlines();
        let expression = self.expression(0)?;
        self.skip_newlines();
        self.consume(TokenKind::RightParen, "esperado ')' após a condição")?;
        Ok(expression)
    }

    fn block_or_statement(
        &mut self,
        allow_debug_close: bool,
    ) -> Result<Statement, Vec<Diagnostic>> {
        self.skip_newlines();
        let token = self.peek().clone();
        if self.matches(&TokenKind::LeftBrace) {
            self.block_statement(token, allow_debug_close)
        } else {
            self.statement()
        }
    }
}
