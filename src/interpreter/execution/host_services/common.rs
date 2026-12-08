use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn value_to_host(
        value: &Value,
        expression: &Expression,
        depth: usize,
    ) -> Result<HostValue, Diagnostic> {
        if depth > MAX_ARRAY_DIMENSIONS {
            return Err(runtime_error(
                expression,
                "o valor contém arrays aninhados em excesso",
            ));
        }
        match value {
            Value::Integer(value) => Ok(HostValue::Integer(*value)),
            Value::Real(value) => Ok(HostValue::Real(*value)),
            Value::Logical(value) => Ok(HostValue::Logical(*value)),
            Value::Character(value) => Ok(HostValue::Character(*value)),
            Value::String(value) => Ok(HostValue::String(value.clone())),
            Value::Array(values) => values
                .borrow()
                .iter()
                .map(|value| Self::value_to_host(&value.borrow(), expression, depth + 1))
                .collect::<Result<Vec<_>, _>>()
                .map(HostValue::Array),
            Value::Null => Ok(HostValue::Null),
        }
    }
}
