use super::*;

impl<'a> Analyzer<'a> {
    pub(super) fn constant_type(&self, library: &str, name: &str) -> Option<ValueType> {
        let valid = match library {
            "Matematica" => name == "PI",
            "Arquivos" => matches!(name, "MODO_LEITURA" | "MODO_ESCRITA" | "MODO_ACRESCENTAR"),
            "Objetos" => matches!(
                name,
                "TIPO_INTEIRO"
                    | "TIPO_CADEIA"
                    | "TIPO_CARACTER"
                    | "TIPO_REAL"
                    | "TIPO_LOGICO"
                    | "TIPO_OBJETO"
                    | "TIPO_VETOR"
            ),
            "ServicosWeb" => matches!(name, "OBTER" | "PUBLICAR" | "ATUALIZAR" | "EXCLUIR"),
            "Mouse" => matches!(name, "BOTAO_ESQUERDO" | "BOTAO_DIREITO" | "BOTAO_MEIO"),
            "Calendario" => matches!(
                name,
                "DIA_DOMINGO"
                    | "DIA_SEGUNDA_FEIRA"
                    | "DIA_TERCA_FEIRA"
                    | "DIA_QUARTA_FEIRA"
                    | "DIA_QUINTA_FEIRA"
                    | "DIA_SEXTA_FEIRA"
                    | "DIA_SABADO"
                    | "MES_JANEIRO"
                    | "MES_FEVEREIRO"
                    | "MES_MARCO"
                    | "MES_ABRIL"
                    | "MES_MAIO"
                    | "MES_JUNHO"
                    | "MES_JULHO"
                    | "MES_AGOSTO"
                    | "MES_SETEMBRO"
                    | "MES_OUTUBRO"
                    | "MES_NOVEMBRO"
                    | "MES_DEZEMBRO"
            ),
            "Teclado" => crate::keyboard::constant_code(name).is_some(),
            "Graficos" => crate::graphics_constants::constant_value(name).is_some(),
            _ => false,
        };
        valid.then_some(if library == "Matematica" {
            ValueType::Scalar(Type::Real)
        } else {
            ValueType::Scalar(Type::Integer)
        })
    }

    pub(super) fn expect_variable_type(
        &self,
        expected: Type,
        dimensions: usize,
        actual: ValueType,
        expression: &Expression,
    ) -> Result<(), Vec<Diagnostic>> {
        let expected = if dimensions == 0 {
            ValueType::Scalar(expected)
        } else {
            ValueType::Array(expected, dimensions)
        };
        self.expect_compatible(expected, actual, expression)
    }

    pub(super) fn expect_scalar(
        &self,
        actual: ValueType,
        expected: Type,
        expression: &Expression,
    ) -> Result<(), Vec<Diagnostic>> {
        self.expect_compatible(ValueType::Scalar(expected), actual, expression)
    }

    pub(super) fn expect_compatible(
        &self,
        expected: ValueType,
        actual: ValueType,
        expression: &Expression,
    ) -> Result<(), Vec<Diagnostic>> {
        let compatible = expected == actual
            || expected == ValueType::Scalar(Type::Real)
                && actual == ValueType::Scalar(Type::Integer)
            || actual == ValueType::Unknown;
        if compatible {
            Ok(())
        } else {
            Err(vec![self.error_at(
                DiagnosticKind::Type,
                format!(
                    "tipo incompatível: esperado {}, recebido {}",
                    type_label(expected),
                    type_label(actual)
                ),
                expression.line,
                expression.column,
            )])
        }
    }

    pub(super) fn expect_builtin_argument(
        &self,
        expected: BuiltinArgument,
        actual: ValueType,
        expression: &Expression,
    ) -> Result<(), Vec<Diagnostic>> {
        let compatible = match expected {
            BuiltinArgument::Integer => actual == ValueType::Scalar(Type::Integer),
            BuiltinArgument::Real => is_numeric(actual),
            BuiltinArgument::Logical => actual == ValueType::Scalar(Type::Logical),
            BuiltinArgument::Character => actual == ValueType::Scalar(Type::Character),
            BuiltinArgument::String => actual == ValueType::Scalar(Type::String),
            BuiltinArgument::Array(expected_type, dimensions)
            | BuiltinArgument::ArrayReference(expected_type, dimensions) => {
                matches!(actual, ValueType::Array(actual_type, actual_dimensions)
                    if actual_dimensions == dimensions
                        && expected_type.map_or(true, |expected_type| actual_type == expected_type))
            }
            BuiltinArgument::Any => actual != ValueType::Void,
        };
        if compatible || actual == ValueType::Unknown {
            Ok(())
        } else {
            Err(vec![self.error_at(
                DiagnosticKind::Type,
                format!(
                    "tipo incompatível para argumento: esperado {}, recebido {}",
                    expected.label(),
                    type_label(actual)
                ),
                expression.line,
                expression.column,
            )])
        }
    }

    pub(super) fn constant_integer(&self, expression: &Expression) -> Option<i64> {
        match &expression.kind {
            ExpressionKind::Integer(value) => Some(*value),
            ExpressionKind::Variable(name) => self
                .lookup(name)
                .filter(|variable| variable.is_constant)
                .and_then(|variable| variable.constant_integer),
            ExpressionKind::Unary {
                operator: UnaryOperator::Negate,
                operand,
            } => self.constant_integer(operand)?.checked_neg(),
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let left = i32::try_from(self.constant_integer(left)?).ok()?;
                let right = i32::try_from(self.constant_integer(right)?).ok()?;
                let value = match operator {
                    BinaryOperator::Add => left.wrapping_add(right),
                    BinaryOperator::Subtract => left.wrapping_sub(right),
                    BinaryOperator::Multiply => left.wrapping_mul(right),
                    BinaryOperator::Divide => left.checked_div(right)?,
                    BinaryOperator::Remainder => left.checked_rem(right)?,
                    BinaryOperator::BitAnd => left & right,
                    BinaryOperator::BitOr => left | right,
                    BinaryOperator::BitXor => left ^ right,
                    BinaryOperator::ShiftLeft => left.wrapping_shl(right as u32),
                    BinaryOperator::ShiftRight => left.wrapping_shr(right as u32),
                    _ => return None,
                };
                Some(i64::from(value))
            }
            _ => None,
        }
    }

    pub(super) fn check_arity(
        &self,
        name: &str,
        arguments: &[Expression],
        expected: usize,
        expression: &Expression,
    ) -> Result<(), Vec<Diagnostic>> {
        if arguments.len() == expected {
            Ok(())
        } else {
            Err(vec![self.error_at(
                DiagnosticKind::Type,
                format!(
                    "a função '{name}' espera {expected} argumento(s), recebeu {}",
                    arguments.len()
                ),
                expression.line,
                expression.column,
            )])
        }
    }
}
