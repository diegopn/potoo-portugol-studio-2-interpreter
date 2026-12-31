use super::*;

impl Parser<'_> {
    pub(super) fn expression(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<Expression, Vec<Diagnostic>> {
        if self.expression_depth >= MAX_EXPRESSION_NESTING {
            return Err(self.error("expressão excede o limite de aninhamento"));
        }
        self.expression_depth += 1;
        let result = self.expression_inner(minimum_precedence);
        self.expression_depth -= 1;
        result
    }

    pub(super) fn assignment_or_expression(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        let target = self.expression(0)?;
        let operator = match &self.peek().kind {
            TokenKind::Equal => Some(AssignmentOperator::Assign),
            TokenKind::PlusEqual => Some(AssignmentOperator::Add),
            TokenKind::MinusEqual => Some(AssignmentOperator::Subtract),
            TokenKind::StarEqual => Some(AssignmentOperator::Multiply),
            TokenKind::SlashEqual => Some(AssignmentOperator::Divide),
            _ => None,
        };
        let Some(operator) = operator else {
            return Ok(target);
        };
        self.advance();
        let value = self.expression(0)?;
        Ok(Expression {
            line: target.line,
            column: target.column,
            kind: ExpressionKind::Assign {
                target: Box::new(target),
                operator,
                value: Box::new(value),
            },
        })
    }

    fn expression_inner(&mut self, minimum_precedence: u8) -> Result<Expression, Vec<Diagnostic>> {
        self.skip_newlines();
        let (mut left, mut left_was_parenthesized) = self.prefix()?;
        let mut left_height = expression_height(&left);
        loop {
            if self.check(&TokenKind::LeftParen) && 25 >= minimum_precedence {
                if !is_callable_name(&left) {
                    return Err(self.error("a chamada deve usar um nome de função ou biblioteca"));
                }
                self.advance();
                let mut arguments = Vec::new();
                let mut argument_height = 0;
                self.skip_newlines();
                if !self.check(&TokenKind::RightParen) {
                    loop {
                        let argument = self.assignment_or_expression()?;
                        argument_height = argument_height.max(expression_height(&argument));
                        arguments.push(argument);
                        self.skip_newlines();
                        if !self.matches(&TokenKind::Comma) {
                            break;
                        }
                        self.skip_newlines();
                    }
                }
                self.consume(TokenKind::RightParen, "esperado ')' após os argumentos")?;
                left_height = left_height.max(argument_height) + 1;
                self.check_expression_height(left_height)?;
                left = Expression {
                    line: left.line,
                    column: left.column,
                    kind: ExpressionKind::Call {
                        callee: Box::new(left),
                        arguments,
                    },
                };
                left_was_parenthesized = false;
                continue;
            }
            if self.check(&TokenKind::LeftBracket) && 25 >= minimum_precedence {
                if !is_array_reference(&left) || array_reference_depth(&left) == 2 {
                    return Err(self.error("referência de vetor inválida"));
                }
                self.advance();
                let index = self.expression(0)?;
                left_height = left_height.max(expression_height(&index)) + 1;
                self.check_expression_height(left_height)?;
                self.consume(TokenKind::RightBracket, "esperado ']' após o índice")?;
                left = Expression {
                    line: left.line,
                    column: left.column,
                    kind: ExpressionKind::Index {
                        target: Box::new(left),
                        index: Box::new(index),
                    },
                };
                left_was_parenthesized = false;
                continue;
            }
            if self.check(&TokenKind::Dot) && 25 >= minimum_precedence {
                if !matches!(&left.kind, ExpressionKind::Variable(_)) {
                    return Err(self.error("o escopo da biblioteca deve ser um identificador"));
                }
                self.advance();
                let name = self.consume_identifier("esperado um nome após '.'")?;
                left_height += 1;
                self.check_expression_height(left_height)?;
                left = Expression {
                    line: left.line,
                    column: left.column,
                    kind: ExpressionKind::Member {
                        target: Box::new(left),
                        name,
                    },
                };
                left_was_parenthesized = false;
                continue;
            }
            if self.check(&TokenKind::PlusPlus) || self.check(&TokenKind::MinusMinus) {
                if 25 < minimum_precedence {
                    break;
                }
                if left_was_parenthesized || !is_increment_target(&left) {
                    return Err(self.error("incremento exige uma variável ou elemento de vetor"));
                }
                let operator = if self.matches(&TokenKind::PlusPlus) {
                    PostfixOperator::Increment
                } else {
                    self.advance();
                    PostfixOperator::Decrement
                };
                left_height += 1;
                self.check_expression_height(left_height)?;
                left = Expression {
                    line: left.line,
                    column: left.column,
                    kind: ExpressionKind::Postfix {
                        target: Box::new(left),
                        operator,
                    },
                };
                continue;
            }

            let Some((precedence, operator)) = self.binary_operator() else {
                break;
            };
            if precedence < minimum_precedence {
                break;
            }
            self.advance();
            if self.check(&TokenKind::Plus) || self.check(&TokenKind::Minus) {
                return Err(self.error("use parênteses ao aplicar sinal após um operador binário, por exemplo 3 + (-2)"));
            }
            let right = self.expression(precedence + 1)?;
            left_height = left_height.max(expression_height(&right)) + 1;
            self.check_expression_height(left_height)?;
            let line = left.line;
            let column = left.column;
            left = Expression {
                kind: ExpressionKind::Binary {
                    left: Box::new(left),
                    operator: operator.binary(),
                    right: Box::new(right),
                },
                line,
                column,
            };
            left_was_parenthesized = false;
        }
        Ok(left)
    }

    fn check_expression_height(&self, height: usize) -> Result<(), Vec<Diagnostic>> {
        if height > MAX_EXPRESSION_NESTING {
            Err(self.error("expressão excede o limite de aninhamento"))
        } else {
            Ok(())
        }
    }

    fn prefix(&mut self) -> Result<(Expression, bool), Vec<Diagnostic>> {
        let token = self.advance().clone();
        let expression = match token.kind {
            TokenKind::Integer(value) => ExpressionKind::Integer(value),
            TokenKind::Real(value) => ExpressionKind::Real(value),
            TokenKind::String(value) => ExpressionKind::String(value),
            TokenKind::Character(value) => ExpressionKind::Character(value),
            TokenKind::Utf16Character(value) => ExpressionKind::Utf16Character(value),
            TokenKind::Utf16String(value) => ExpressionKind::Utf16String(value),
            TokenKind::Identifier(value) if value == "verdadeiro" => ExpressionKind::Logical(true),
            TokenKind::Identifier(value) if value == "falso" => ExpressionKind::Logical(false),
            TokenKind::Identifier(value) if value == "nao" => ExpressionKind::Unary {
                operator: UnaryOperator::Not,
                operand: Box::new(self.expression(25)?),
            },
            TokenKind::Identifier(value) if !is_reserved_word(&value) => {
                ExpressionKind::Variable(value)
            }
            TokenKind::PlusPlus => {
                if self.check(&TokenKind::LeftParen) {
                    return Err(self.error("incremento exige uma variável ou elemento de vetor"));
                }
                let target = self.expression(25)?;
                if !is_increment_target(&target) {
                    return Err(self.error("incremento exige uma variável ou elemento de vetor"));
                }
                return Ok((
                    Expression {
                        kind: ExpressionKind::Prefix {
                            target: Box::new(target),
                            operator: PostfixOperator::Increment,
                        },
                        line: token.line,
                        column: token.column,
                    },
                    false,
                ));
            }
            TokenKind::MinusMinus => {
                if self.check(&TokenKind::LeftParen) {
                    return Err(self.error("decremento exige uma variável ou elemento de vetor"));
                }
                let target = self.expression(25)?;
                if !is_increment_target(&target) {
                    return Err(self.error("decremento exige uma variável ou elemento de vetor"));
                }
                return Ok((
                    Expression {
                        kind: ExpressionKind::Prefix {
                            target: Box::new(target),
                            operator: PostfixOperator::Decrement,
                        },
                        line: token.line,
                        column: token.column,
                    },
                    false,
                ));
            }
            TokenKind::Plus => ExpressionKind::Unary {
                operator: UnaryOperator::Positive,
                operand: Box::new(self.expression(25)?),
            },
            TokenKind::Minus => ExpressionKind::Unary {
                operator: UnaryOperator::Negate,
                operand: Box::new(self.expression(25)?),
            },
            TokenKind::BitNot => ExpressionKind::Unary {
                operator: UnaryOperator::BitNot,
                operand: Box::new(self.expression(25)?),
            },
            TokenKind::LeftParen => {
                self.skip_newlines();
                let inner = self.expression(0)?;
                self.skip_newlines();
                self.consume(TokenKind::RightParen, "esperado ')' após a expressão")?;
                return Ok((inner, true));
            }
            _ => return Err(self.error_at(&token, "esperada uma expressão")),
        };
        Ok((
            Expression {
                kind: expression,
                line: token.line,
                column: token.column,
            },
            false,
        ))
    }

    fn binary_operator(&self) -> Option<(u8, Operator)> {
        let result = match &self.peek().kind {
            TokenKind::Identifier(word) if word == "ou" => (12, Operator::Or),
            TokenKind::Identifier(word) if word == "e" => (13, Operator::And),
            TokenKind::Pipe => (7, Operator::BitOr),
            TokenKind::Caret => (11, Operator::BitXor),
            TokenKind::Ampersand => (8, Operator::BitAnd),
            TokenKind::EqualEqual => (19, Operator::Equal),
            TokenKind::BangEqual => (18, Operator::NotEqual),
            TokenKind::Less => (16, Operator::Less),
            TokenKind::LessEqual => (15, Operator::LessEqual),
            TokenKind::Greater => (17, Operator::Greater),
            TokenKind::GreaterEqual => (14, Operator::GreaterEqual),
            TokenKind::ShiftLeft => (10, Operator::ShiftLeft),
            TokenKind::ShiftRight => (9, Operator::ShiftRight),
            TokenKind::Plus => (21, Operator::Add),
            TokenKind::Minus => (20, Operator::Subtract),
            TokenKind::Star => (24, Operator::Multiply),
            TokenKind::Slash => (23, Operator::Divide),
            TokenKind::Percent => (22, Operator::Remainder),
            _ => return None,
        };
        Some(result)
    }
}

#[derive(Clone, Copy)]
enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    BitAnd,
    BitOr,
    BitXor,
    ShiftLeft,
    ShiftRight,
    And,
    Or,
}

impl Operator {
    fn binary(self) -> BinaryOperator {
        match self {
            Self::Add => BinaryOperator::Add,
            Self::Subtract => BinaryOperator::Subtract,
            Self::Multiply => BinaryOperator::Multiply,
            Self::Divide => BinaryOperator::Divide,
            Self::Remainder => BinaryOperator::Remainder,
            Self::Equal => BinaryOperator::Equal,
            Self::NotEqual => BinaryOperator::NotEqual,
            Self::Less => BinaryOperator::Less,
            Self::LessEqual => BinaryOperator::LessEqual,
            Self::Greater => BinaryOperator::Greater,
            Self::GreaterEqual => BinaryOperator::GreaterEqual,
            Self::BitAnd => BinaryOperator::BitAnd,
            Self::BitOr => BinaryOperator::BitOr,
            Self::BitXor => BinaryOperator::BitXor,
            Self::ShiftLeft => BinaryOperator::ShiftLeft,
            Self::ShiftRight => BinaryOperator::ShiftRight,
            Self::And => BinaryOperator::And,
            Self::Or => BinaryOperator::Or,
        }
    }
}

fn is_callable_name(expression: &Expression) -> bool {
    match &expression.kind {
        ExpressionKind::Variable(_) => true,
        ExpressionKind::Member { target, .. } => {
            matches!(&target.kind, ExpressionKind::Variable(_))
        }
        _ => false,
    }
}

fn is_array_reference(expression: &Expression) -> bool {
    match &expression.kind {
        ExpressionKind::Variable(_) => true,
        ExpressionKind::Member { target, .. } => {
            matches!(&target.kind, ExpressionKind::Variable(_))
        }
        ExpressionKind::Index { target, .. } => is_array_reference(target),
        _ => false,
    }
}

fn array_reference_depth(expression: &Expression) -> usize {
    match &expression.kind {
        ExpressionKind::Index { target, .. } => array_reference_depth(target) + 1,
        _ => 0,
    }
}

fn is_increment_target(expression: &Expression) -> bool {
    match &expression.kind {
        ExpressionKind::Variable(_) => true,
        ExpressionKind::Index { target, .. } => is_increment_target(target),
        _ => false,
    }
}

fn expression_height(expression: &Expression) -> usize {
    let child_height = match &expression.kind {
        ExpressionKind::ArrayLiteral(values) => {
            values.iter().map(expression_height).max().unwrap_or(0)
        }
        ExpressionKind::Unary { operand, .. } => expression_height(operand),
        ExpressionKind::Binary { left, right, .. }
        | ExpressionKind::Assign {
            target: left,
            value: right,
            ..
        }
        | ExpressionKind::Index {
            target: left,
            index: right,
        } => expression_height(left).max(expression_height(right)),
        ExpressionKind::Call { callee, arguments } => arguments
            .iter()
            .map(expression_height)
            .fold(expression_height(callee), usize::max),
        ExpressionKind::Member { target, .. }
        | ExpressionKind::Postfix { target, .. }
        | ExpressionKind::Prefix { target, .. } => expression_height(target),
        ExpressionKind::Integer(_)
        | ExpressionKind::Real(_)
        | ExpressionKind::Logical(_)
        | ExpressionKind::Character(_)
        | ExpressionKind::String(_)
        | ExpressionKind::Utf16Character(_)
        | ExpressionKind::Utf16String(_)
        | ExpressionKind::Variable(_) => 0,
    };
    child_height
        + usize::from(matches!(
            &expression.kind,
            ExpressionKind::Unary { .. }
                | ExpressionKind::Binary { .. }
                | ExpressionKind::Assign { .. }
                | ExpressionKind::Call { .. }
                | ExpressionKind::Index { .. }
                | ExpressionKind::Member { .. }
                | ExpressionKind::Postfix { .. }
                | ExpressionKind::Prefix { .. }
        ))
}
