use super::*;

impl<'a> Analyzer<'a> {
    pub(super) fn binary_type(
        &self,
        operator: BinaryOperator,
        left: ValueType,
        right: ValueType,
        expression: &Expression,
    ) -> Result<ValueType, Vec<Diagnostic>> {
        use BinaryOperator as Op;
        let invalid = || {
            vec![self.error_at(
                DiagnosticKind::Type,
                "tipos incompatíveis para esta operação",
                expression.line,
                expression.column,
            )]
        };
        match operator {
            Op::Add
                if left == ValueType::Scalar(Type::String)
                    || right == ValueType::Scalar(Type::String)
                    || left == ValueType::Scalar(Type::Character)
                        && right == ValueType::Scalar(Type::Character) =>
            {
                Ok(ValueType::Scalar(Type::String))
            }
            Op::Add
                if left == ValueType::Scalar(Type::Logical)
                    && right == ValueType::Scalar(Type::Logical) =>
            {
                Ok(ValueType::Scalar(Type::Logical))
            }
            Op::Add | Op::Subtract | Op::Multiply | Op::Divide => {
                if is_numeric(left) && is_numeric(right) {
                    Ok(
                        if left == ValueType::Scalar(Type::Integer)
                            && right == ValueType::Scalar(Type::Integer)
                        {
                            ValueType::Scalar(Type::Integer)
                        } else {
                            ValueType::Scalar(Type::Real)
                        },
                    )
                } else {
                    Err(invalid())
                }
            }
            Op::Remainder
            | Op::BitAnd
            | Op::BitOr
            | Op::BitXor
            | Op::ShiftLeft
            | Op::ShiftRight => {
                if left == ValueType::Scalar(Type::Integer)
                    && right == ValueType::Scalar(Type::Integer)
                {
                    Ok(ValueType::Scalar(Type::Integer))
                } else {
                    Err(invalid())
                }
            }
            Op::Equal | Op::NotEqual => {
                let compatible = matches!(left, ValueType::Scalar(_)) && left == right
                    || is_numeric(left) && is_numeric(right)
                    || left == ValueType::Unknown
                        && !matches!(right, ValueType::Array(_, _) | ValueType::Void)
                    || right == ValueType::Unknown
                        && !matches!(left, ValueType::Array(_, _) | ValueType::Void);
                if !compatible {
                    return Err(invalid());
                }
                Ok(ValueType::Scalar(Type::Logical))
            }
            Op::Less | Op::LessEqual | Op::Greater | Op::GreaterEqual => {
                if is_numeric(left) && is_numeric(right)
                    || left == right
                        && matches!(left, ValueType::Scalar(Type::String | Type::Character))
                {
                    Ok(ValueType::Scalar(Type::Logical))
                } else {
                    Err(invalid())
                }
            }
            Op::And | Op::Or => {
                if left == ValueType::Scalar(Type::Logical)
                    && right == ValueType::Scalar(Type::Logical)
                {
                    Ok(ValueType::Scalar(Type::Logical))
                } else {
                    Err(invalid())
                }
            }
        }
    }

    pub(super) fn target(
        &mut self,
        expression: &Expression,
    ) -> Result<(ValueType, bool), Vec<Diagnostic>> {
        match &expression.kind {
            ExpressionKind::Variable(name) => self
                .lookup(name)
                .map(|variable| (variable_type(variable), variable.is_constant))
                .ok_or_else(|| {
                    vec![self.error_at(
                        DiagnosticKind::Type,
                        format!("variável '{name}' não declarada"),
                        expression.line,
                        expression.column,
                    )]
                }),
            ExpressionKind::Index { target, index } => {
                let (target_type, constant) = self.target(target)?;
                let index_type = self.expression(index)?;
                self.expect_scalar(index_type, Type::Integer, index)?;
                match target_type {
                    ValueType::Array(ty, 1) => Ok((ValueType::Scalar(ty), constant)),
                    ValueType::Array(ty, dimensions) => {
                        Ok((ValueType::Array(ty, dimensions - 1), constant))
                    }
                    _ => Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "o valor indexado não é um vetor",
                        target.line,
                        target.column,
                    )]),
                }
            }
            _ => Err(vec![self.error_at(
                DiagnosticKind::Type,
                "esperada uma variável para atribuição",
                expression.line,
                expression.column,
            )]),
        }
    }
}
