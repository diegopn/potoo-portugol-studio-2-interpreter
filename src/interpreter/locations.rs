use super::*;

pub(super) trait HasLocation {
    fn line(&self) -> usize;
    fn column(&self) -> usize;
}

impl HasLocation for Expression {
    fn line(&self) -> usize {
        self.line
    }
    fn column(&self) -> usize {
        self.column
    }
}

impl HasLocation for Statement {
    fn line(&self) -> usize {
        self.line
    }
    fn column(&self) -> usize {
        self.column
    }
}

impl<T: HasLocation> HasLocation for Box<T> {
    fn line(&self) -> usize {
        self.as_ref().line()
    }
    fn column(&self) -> usize {
        self.as_ref().column()
    }
}

pub(super) fn type_name(ty: Type) -> &'static str {
    match ty {
        Type::Integer => "inteiro",
        Type::Real => "real",
        Type::Logical => "logico",
        Type::Character => "caracter",
        Type::String => "cadeia",
        Type::Void => "vazio",
    }
}

pub(super) fn value_type(value: &Value) -> Option<Type> {
    match value {
        Value::Integer(_) => Some(Type::Integer),
        Value::Real(_) => Some(Type::Real),
        Value::Logical(_) => Some(Type::Logical),
        Value::Character(_) | Value::Utf16Character(_) => Some(Type::Character),
        Value::String(_) | Value::Utf16String(_) => Some(Type::String),
        Value::Array(_) | Value::Null => None,
    }
}

pub(super) fn string_array(
    value: &Value,
    expression: &Expression,
) -> Result<Vec<String>, Diagnostic> {
    let Value::Array(values) = value else {
        return Err(runtime_error(expression, "esperado um vetor de cadeia"));
    };
    values
        .borrow()
        .iter()
        .map(|value| match &*value.borrow() {
            Value::String(value) => Ok(value.clone()),
            other => Err(runtime_error(
                expression,
                format!(
                    "esperado um vetor de cadeia, recebido vetor de {}",
                    other.type_name()
                ),
            )),
        })
        .collect()
}

pub(super) fn set_string_array(
    target: &Value,
    entries: &[String],
    max_string_bytes: usize,
    expression: &Expression,
) -> Result<(), Diagnostic> {
    let Value::Array(values) = target else {
        return Err(runtime_error(expression, "esperado um vetor de cadeia"));
    };
    if entries.iter().any(|entry| entry.len() > max_string_bytes) {
        return Err(runtime_error(
            expression,
            format!("texto excede o limite de {max_string_bytes} bytes"),
        ));
    }
    let values = values.borrow_mut();
    if entries.len() > values.len() {
        return Err(runtime_error(
            expression,
            format!(
                "vetor destino comporta {} elementos, mas são necessários {}",
                values.len(),
                entries.len()
            ),
        ));
    }
    for (slot, entry) in values.iter().zip(entries) {
        *slot.borrow_mut() = Value::String(entry.clone());
    }
    for slot in values.iter().skip(entries.len()) {
        *slot.borrow_mut() = Value::String(String::new());
    }
    Ok(())
}

pub(super) fn property_value_from_runtime(value: &Value) -> PropertyValue {
    match value {
        Value::Integer(value) => PropertyValue::Integer(*value),
        Value::Real(value) => PropertyValue::Real(*value),
        Value::Logical(value) => PropertyValue::Logical(*value),
        Value::Character(value) => PropertyValue::Character(*value),
        Value::String(value) => PropertyValue::String(value.clone()),
        Value::Utf16Character(value) => PropertyValue::Utf16Character(*value),
        Value::Utf16String(value) => PropertyValue::Utf16String(value.clone()),
        Value::Array(values) => PropertyValue::Array(
            values
                .borrow()
                .iter()
                .map(|value| property_value_from_runtime(&value.borrow()))
                .collect(),
        ),
        Value::Null => PropertyValue::Null,
    }
}
