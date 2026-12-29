use super::*;

pub(super) fn make_array(ty: Type, dimensions: &[usize]) -> Value {
    let length = dimensions.first().copied().unwrap_or_default();
    let values = (0..length)
        .map(|_| {
            let value = if dimensions.len() > 1 {
                make_array(ty, &dimensions[1..])
            } else {
                Value::default_for(ty)
            };
            Rc::new(RefCell::new(value))
        })
        .collect();
    Value::Array(Rc::new(RefCell::new(values)))
}

pub(super) fn evaluate_binary(
    operator: BinaryOperator,
    left: Value,
    right: Value,
    expression: &Expression,
) -> Result<Value, Diagnostic> {
    use BinaryOperator as Op;
    match operator {
        Op::Add => match (&left, &right) {
            (Value::Logical(left), Value::Logical(right)) => Ok(Value::Logical(*left || *right)),
            (Value::String(_) | Value::Utf16String(_), _)
            | (_, Value::String(_) | Value::Utf16String(_))
            | (
                Value::Character(_) | Value::Utf16Character(_),
                Value::Character(_) | Value::Utf16Character(_),
            ) => {
                let mut units = left.output_units();
                units.extend(right.output_units());
                Ok(Value::from_units(units))
            }
            _ => numeric_binary(left, right, expression, i32::wrapping_add, |a, b| a + b),
        },
        Op::Subtract => numeric_binary(left, right, expression, i32::wrapping_sub, |a, b| a - b),
        Op::Multiply => numeric_binary(left, right, expression, i32::wrapping_mul, |a, b| a * b),
        Op::Divide => {
            if let (Value::Integer(left), Value::Integer(right)) = (&left, &right) {
                if *right == 0 {
                    return Err(runtime_error(expression, "divisão por zero"));
                }
                return Ok(Value::Integer(
                    (*left as i32).wrapping_div(*right as i32) as i64
                ));
            }
            let right_number = right.as_number(expression)?;
            let result = left.as_number(expression)? / right_number;
            Ok(Value::Real(result))
        }
        Op::Remainder => {
            let divisor = right.as_integer(expression)?;
            if divisor == 0 {
                return Err(runtime_error(expression, "resto de divisão por zero"));
            }
            Ok(Value::Integer(
                (left.as_integer(expression)? as i32).wrapping_rem(divisor as i32) as i64,
            ))
        }
        Op::Equal => Ok(Value::Logical(values_equal(&left, &right))),
        Op::NotEqual => Ok(Value::Logical(!values_equal(&left, &right))),
        Op::BitAnd => Ok(Value::Integer(
            ((left.as_integer(expression)? as i32) & (right.as_integer(expression)? as i32)) as i64,
        )),
        Op::BitOr => Ok(Value::Integer(
            ((left.as_integer(expression)? as i32) | (right.as_integer(expression)? as i32)) as i64,
        )),
        Op::BitXor => Ok(Value::Integer(
            ((left.as_integer(expression)? as i32) ^ (right.as_integer(expression)? as i32)) as i64,
        )),
        Op::ShiftLeft | Op::ShiftRight => {
            let left = left.as_integer(expression)?;
            let amount = right.as_integer(expression)?;
            let amount = amount as u32 & (i32::BITS - 1);
            Ok(Value::Integer(if operator == Op::ShiftLeft {
                (left as i32).wrapping_shl(amount) as i64
            } else {
                ((left as i32) >> amount) as i64
            }))
        }
        Op::Less | Op::LessEqual | Op::Greater | Op::GreaterEqual => {
            let comparison = match (&left, &right) {
                (
                    Value::Character(_) | Value::Utf16Character(_),
                    Value::Character(_) | Value::Utf16Character(_),
                ) => left.output_units().cmp(&right.output_units()),
                _ => {
                    let left = left.as_number(expression)?;
                    let right = right.as_number(expression)?;
                    let Some(ordering) = left.partial_cmp(&right) else {
                        return Ok(Value::Logical(false));
                    };
                    ordering
                }
            };
            Ok(Value::Logical(match operator {
                Op::Less => comparison == Ordering::Less,
                Op::LessEqual => comparison != Ordering::Greater,
                Op::Greater => comparison == Ordering::Greater,
                Op::GreaterEqual => comparison != Ordering::Less,
                _ => unreachable!(),
            }))
        }
        Op::And | Op::Or => {
            let left = left.as_logical(expression)?;
            let right = right.as_logical(expression)?;
            Ok(Value::Logical(if operator == Op::And {
                left && right
            } else {
                left || right
            }))
        }
    }
}

pub(super) fn numeric_binary(
    left: Value,
    right: Value,
    expression: &Expression,
    integer_operation: impl FnOnce(i32, i32) -> i32,
    real_operation: impl FnOnce(f64, f64) -> f64,
) -> Result<Value, Diagnostic> {
    match (left, right) {
        (Value::Integer(left), Value::Integer(right)) => Ok(Value::Integer(integer_operation(
            left as i32,
            right as i32,
        ) as i64)),
        (left, right) => {
            let result = real_operation(left.as_number(expression)?, right.as_number(expression)?);
            Ok(Value::Real(result))
        }
    }
}

pub(super) fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Integer(left), Value::Integer(right)) => left == right,
        (Value::Real(left), Value::Real(right)) => left == right,
        (Value::Integer(left), Value::Real(right)) => *left as f64 == *right,
        (Value::Real(left), Value::Integer(right)) => *left == *right as f64,
        (Value::Logical(left), Value::Logical(right)) => left == right,
        (Value::Character(left), Value::Character(right)) => left == right,
        (Value::String(left), Value::String(right)) => left == right,
        (Value::String(_) | Value::Utf16String(_), Value::Utf16String(_))
        | (Value::Utf16String(_), Value::String(_))
        | (Value::Character(_) | Value::Utf16Character(_), Value::Utf16Character(_))
        | (Value::Utf16Character(_), Value::Character(_)) => {
            left.output_units() == right.output_units()
        }
        (Value::Null, Value::Null) => true,
        _ => false,
    }
}

pub(super) fn callable_name(expression: &Expression) -> Option<String> {
    match &expression.kind {
        ExpressionKind::Variable(name) => Some(name.clone()),
        ExpressionKind::Member { target, name } => {
            let ExpressionKind::Variable(module) = &target.kind else {
                return None;
            };
            Some(format!("{module}.{name}"))
        }
        _ => None,
    }
}

pub(super) fn json_http_headers() -> Vec<(String, String)> {
    vec![
        ("Accept".to_owned(), "application/json".to_owned()),
        ("Content-Type".to_owned(), "application/json".to_owned()),
    ]
}

pub(super) fn web_service_response(
    response: crate::HttpResponse,
    expression: &Expression,
) -> Result<String, Diagnostic> {
    if response.status != 200 {
        return Ok(format!(
            "Requisição falhou: código HTTP: {}",
            response.status
        ));
    }
    let text = String::from_utf8(response.body)
        .map_err(|_| runtime_error(expression, "a resposta não contém texto UTF-8 válido"))?;
    Ok(text.lines().collect())
}
