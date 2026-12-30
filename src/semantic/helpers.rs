use super::*;

pub(super) fn variable_type(variable: &VariableInfo) -> ValueType {
    if variable.dimensions == 0 {
        ValueType::Scalar(variable.ty)
    } else {
        ValueType::Array(variable.ty, variable.dimensions)
    }
}

pub(super) fn is_numeric(value: ValueType) -> bool {
    matches!(value, ValueType::Scalar(Type::Integer | Type::Real))
}

pub(super) fn type_label(value: ValueType) -> &'static str {
    match value {
        ValueType::Scalar(Type::Integer) => "inteiro",
        ValueType::Scalar(Type::Real) => "real",
        ValueType::Scalar(Type::Logical) => "lógico",
        ValueType::Scalar(Type::Character) => "caractere",
        ValueType::Scalar(Type::String) => "cadeia",
        ValueType::Scalar(Type::Void) => "vazio",
        ValueType::Array(_, _) => "vetor",
        ValueType::Void => "vazio",
        ValueType::Unknown => "desconhecido",
    }
}

pub(super) fn callable_name(expression: &Expression) -> Option<String> {
    match &expression.kind {
        ExpressionKind::Variable(name) => Some(name.clone()),
        ExpressionKind::Member { target, name } => match &target.kind {
            ExpressionKind::Variable(module) => Some(format!("{module}.{name}")),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn is_reserved_function(name: &str) -> bool {
    crate::language_info::is_builtin_function(name)
}

pub(super) fn is_constant_literal(expression: &Expression) -> bool {
    match &expression.kind {
        ExpressionKind::Integer(_)
        | ExpressionKind::Real(_)
        | ExpressionKind::Logical(_)
        | ExpressionKind::Character(_)
        | ExpressionKind::String(_)
        | ExpressionKind::Utf16Character(_)
        | ExpressionKind::Utf16String(_) => true,
        ExpressionKind::Unary {
            operator: UnaryOperator::Positive | UnaryOperator::Negate,
            operand,
        } => matches!(
            &operand.kind,
            ExpressionKind::Integer(_) | ExpressionKind::Real(_)
        ),
        _ => false,
    }
}

pub(super) fn constant_literal_integer(expression: &Expression) -> Option<i64> {
    match &expression.kind {
        ExpressionKind::Integer(value) => Some(*value),
        ExpressionKind::Unary {
            operator: UnaryOperator::Negate,
            operand,
        } => constant_literal_integer(operand)?.checked_neg(),
        ExpressionKind::Unary {
            operator: UnaryOperator::Positive,
            operand,
        } => constant_literal_integer(operand),
        _ => None,
    }
}

pub(super) fn array_initializer_shape(expression: &Expression) -> Option<Vec<usize>> {
    let ExpressionKind::ArrayLiteral(items) = &expression.kind else {
        return None;
    };
    let first_shape = items.first().and_then(array_initializer_shape);
    if items
        .iter()
        .skip(1)
        .any(|item| array_initializer_shape(item) != first_shape)
    {
        return None;
    }
    let mut shape = vec![items.len()];
    if let Some(first_shape) = first_shape {
        shape.extend(first_shape);
    }
    Some(shape)
}

pub(super) fn array_initializer_matches_dimensions(
    initializer: &Expression,
    declared_sizes: &[Option<usize>],
) -> bool {
    let Some(shape) = array_initializer_shape(initializer) else {
        return false;
    };
    shape.len() == declared_sizes.len()
        && declared_sizes
            .iter()
            .zip(shape)
            .all(|(declared, actual)| declared.map_or(true, |declared| declared == actual))
}
