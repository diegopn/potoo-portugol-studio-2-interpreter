use super::*;

impl<'a> Analyzer<'a> {
    pub(super) fn expression(
        &mut self,
        expression: &Expression,
    ) -> Result<ValueType, Vec<Diagnostic>> {
        match &expression.kind {
            ExpressionKind::Integer(value) => {
                if i32::try_from(*value).is_err() {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "literal inteiro fora do limite de 32 bits",
                        expression.line,
                        expression.column,
                    )]);
                }
                Ok(ValueType::Scalar(Type::Integer))
            }
            ExpressionKind::Real(_) => Ok(ValueType::Scalar(Type::Real)),
            ExpressionKind::Logical(_) => Ok(ValueType::Scalar(Type::Logical)),
            ExpressionKind::Character(_) | ExpressionKind::Utf16Character(_) => {
                Ok(ValueType::Scalar(Type::Character))
            }
            ExpressionKind::String(_) | ExpressionKind::Utf16String(_) => {
                Ok(ValueType::Scalar(Type::String))
            }
            ExpressionKind::ArrayLiteral(values) => {
                let Some(first) = values.first() else {
                    return Ok(ValueType::Unknown);
                };
                let first_type = self.expression(first)?;
                for value in values.iter().skip(1) {
                    let actual = self.expression(value)?;
                    if first_type != actual {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            "todos os valores do vetor devem ter o mesmo tipo",
                            value.line,
                            value.column,
                        )]);
                    }
                }
                Ok(match first_type {
                    ValueType::Scalar(ty) => ValueType::Array(ty, 1),
                    ValueType::Array(ty, dimensions) => {
                        ValueType::Array(ty, dimensions.saturating_add(1))
                    }
                    _ => ValueType::Unknown,
                })
            }
            ExpressionKind::Variable(name) => {
                if let Some(variable) = self.lookup(name) {
                    if !variable.initialized {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            format!("a variável '{}' pode não ter sido inicializada", name),
                            expression.line,
                            expression.column,
                        )]);
                    }
                    Ok(variable_type(variable))
                } else {
                    Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        format!("variável '{name}' não declarada"),
                        expression.line,
                        expression.column,
                    )])
                }
            }
            ExpressionKind::Unary { operator, operand } => {
                if *operator == UnaryOperator::Negate
                    && matches!(&operand.kind, ExpressionKind::Integer(value) if *value == i64::from(i32::MAX) + 1)
                {
                    return Ok(ValueType::Scalar(Type::Integer));
                }
                let value = self.expression(operand)?;
                match operator {
                    UnaryOperator::Not => {
                        self.expect_scalar(value, Type::Logical, operand)?;
                        Ok(ValueType::Scalar(Type::Logical))
                    }
                    UnaryOperator::BitNot => {
                        self.expect_scalar(value, Type::Integer, operand)?;
                        Ok(ValueType::Scalar(Type::Integer))
                    }
                    UnaryOperator::Positive | UnaryOperator::Negate => {
                        if !matches!(value, ValueType::Scalar(Type::Integer | Type::Real)) {
                            return Err(vec![self.error_at(
                                DiagnosticKind::Type,
                                "o operador unário precisa de um número",
                                expression.line,
                                expression.column,
                            )]);
                        }
                        Ok(value)
                    }
                }
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let left_type = self.expression(left)?;
                let after_left = self.scopes.clone();
                let right_type = self.expression(right)?;
                let always_evaluated = matches!(
                    (&left.kind, operator),
                    (ExpressionKind::Logical(true), BinaryOperator::And)
                        | (ExpressionKind::Logical(false), BinaryOperator::Or)
                );
                if matches!(operator, BinaryOperator::And | BinaryOperator::Or) && !always_evaluated
                {
                    self.scopes = after_left;
                }
                self.binary_type(*operator, left_type, right_type, expression)
            }
            ExpressionKind::Assign {
                target,
                operator,
                value,
            } => {
                let (target_type, constant) = self.target(target)?;
                if constant {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "não é possível alterar uma constante",
                        target.line,
                        target.column,
                    )]);
                }
                if *operator != AssignmentOperator::Assign {
                    self.expression(target)?;
                }
                let value_type = self.expression(value)?;
                if *operator == AssignmentOperator::Assign {
                    self.expect_compatible(target_type, value_type, value)?;
                } else {
                    let binary = match operator {
                        AssignmentOperator::Add => BinaryOperator::Add,
                        AssignmentOperator::Subtract => BinaryOperator::Subtract,
                        AssignmentOperator::Multiply => BinaryOperator::Multiply,
                        AssignmentOperator::Divide => BinaryOperator::Divide,
                        AssignmentOperator::Assign => unreachable!(),
                    };
                    let result = self.binary_type(binary, target_type, value_type, expression)?;
                    self.expect_compatible(target_type, result, expression)?;
                }
                self.mark_target_initialized(target);
                Ok(target_type)
            }
            ExpressionKind::Call { callee, arguments } => {
                let Some(name) = callable_name(callee) else {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "a expressão chamada não é uma função",
                        expression.line,
                        expression.column,
                    )]);
                };
                self.call(&name, arguments, expression)
            }
            ExpressionKind::Index { target, index } => {
                let target_type = self.expression(target)?;
                let index_type = self.expression(index)?;
                self.expect_scalar(index_type, Type::Integer, index)?;
                match target_type {
                    ValueType::Array(ty, 1) => Ok(ValueType::Scalar(ty)),
                    ValueType::Array(ty, dimensions) => {
                        Ok(ValueType::Array(ty, dimensions.saturating_sub(1)))
                    }
                    _ => Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "o valor indexado não é um vetor",
                        target.line,
                        target.column,
                    )]),
                }
            }
            ExpressionKind::Member { target, name } => {
                let ExpressionKind::Variable(module) = &target.kind else {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "biblioteca desconhecida",
                        target.line,
                        target.column,
                    )]);
                };
                let Some(library) = self.libraries.get(module) else {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        format!("biblioteca '{module}' não incluída"),
                        target.line,
                        target.column,
                    )]);
                };
                self.constant_type(library, name).ok_or_else(|| {
                    vec![self.error_at(
                        DiagnosticKind::Type,
                        format!("constante '{}.{}' não encontrada", module, name),
                        expression.line,
                        expression.column,
                    )]
                })
            }
            ExpressionKind::Postfix { target, .. } | ExpressionKind::Prefix { target, .. } => {
                let (target_type, constant) = self.target(target)?;
                if constant {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "não é possível alterar uma constante",
                        target.line,
                        target.column,
                    )]);
                }
                self.expect_scalar(target_type, Type::Integer, target)?;
                self.expression(target)?;
                self.mark_target_initialized(target);
                Ok(target_type)
            }
        }
    }
}
