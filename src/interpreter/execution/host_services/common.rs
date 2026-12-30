use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn value_to_host(
        value: &Value,
        expression: &Expression,
        depth: usize,
    ) -> Result<Utf16HostValue, Diagnostic> {
        if depth > MAX_ARRAY_DIMENSIONS {
            return Err(runtime_error(
                expression,
                "o valor contém arrays aninhados em excesso",
            ));
        }
        match value {
            Value::Integer(value) => Ok(Utf16HostValue::Value(HostValue::Integer(*value))),
            Value::Real(value) => Ok(Utf16HostValue::Value(HostValue::Real(*value))),
            Value::Logical(value) => Ok(Utf16HostValue::Value(HostValue::Logical(*value))),
            Value::Character(value) => Ok(Utf16HostValue::Value(HostValue::Character(*value))),
            Value::String(value) => Ok(Utf16HostValue::Value(HostValue::String(value.clone()))),
            Value::Utf16Character(value) => Ok(Utf16HostValue::Character(*value)),
            Value::Utf16String(value) => Ok(Utf16HostValue::String(value.clone())),
            Value::Array(values) => values
                .borrow()
                .iter()
                .map(|value| Self::value_to_host(&value.borrow(), expression, depth + 1))
                .collect::<Result<Vec<_>, _>>()
                .map(Utf16HostValue::Array),
            Value::Null => Ok(Utf16HostValue::Value(HostValue::Null)),
        }
    }
}
