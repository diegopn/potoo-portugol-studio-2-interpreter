use super::*;

pub(in crate::interpreter) fn call_types_builtin(
    name: &str,
    arguments: &[Value],
    expression: &Expression,
) -> Result<Option<Value>, Diagnostic> {
    let function_name = name.to_owned();
    let arity = match function_name.as_str() {
        "cadeia_e_real"
        | "cadeia_e_logico"
        | "cadeia_e_caracter"
        | "cadeia_para_caracter"
        | "cadeia_para_real"
        | "cadeia_para_logico"
        | "inteiro_e_caracter"
        | "inteiro_para_caracter"
        | "inteiro_para_logico"
        | "inteiro_para_real"
        | "caracter_e_inteiro"
        | "caracter_e_logico"
        | "caracter_para_cadeia"
        | "caracter_para_inteiro"
        | "caracter_para_logico"
        | "logico_para_cadeia"
        | "logico_para_inteiro"
        | "logico_para_caracter"
        | "real_para_cadeia"
        | "real_para_inteiro" => 1,
        "cadeia_e_inteiro" | "cadeia_para_inteiro" | "inteiro_para_cadeia" => 2,
        _ => return Ok(None),
    };
    if arguments.len() != arity {
        return Err(runtime_error(
            expression,
            format!("a função 'Tipos.{name}' espera {arity} argumento(s)"),
        ));
    }

    let text_argument = |index: usize| -> Result<String, Diagnostic> {
        match &arguments[index] {
            Value::String(value) => Ok(value.clone()),
            Value::Character(value) => Ok(value.to_string()),
            Value::Utf16Character(_) | Value::Utf16String(_) => Ok(arguments[index].to_text()),
            value => Err(runtime_error(
                expression,
                format!("esperado um texto, recebido {}", value.type_name()),
            )),
        }
    };
    let character_argument = |index: usize| -> Result<u32, Diagnostic> {
        match arguments.get(index) {
            Some(Value::Character(value)) => Ok(*value as u32),
            Some(Value::Utf16Character(value)) => Ok(u32::from(*value)),
            Some(value) => Err(runtime_error(
                expression,
                format!("esperado um caracter, recebido {}", value.type_name()),
            )),
            None => Err(runtime_error(expression, "argumento ausente")),
        }
    };
    let integer_argument =
        |index: usize| -> Result<i64, Diagnostic> { arguments[index].as_integer(expression) };
    let real_argument =
        |index: usize| -> Result<f64, Diagnostic> { arguments[index].as_number(expression) };
    let logical_argument =
        |index: usize| -> Result<bool, Diagnostic> { arguments[index].as_logical(expression) };
    let radix_argument = |index: usize| -> Result<u32, Diagnostic> {
        match integer_argument(index)? {
            2 => Ok(2),
            10 => Ok(10),
            16 => Ok(16),
            _ => Err(runtime_error(expression, "a base deve ser 2, 10 ou 16")),
        }
    };

    let value = match function_name.as_str() {
        "cadeia_e_inteiro" => {
            let text = text_argument(0)?;
            let radix = radix_argument(1)?;
            Value::Logical(is_integer_text(&text, radix))
        }
        "cadeia_e_real" => Value::Logical(is_real_text(&text_argument(0)?)),
        "cadeia_e_logico" => {
            let text = text_argument(0)?;
            Value::Logical(
                text.starts_with("verdadeiro")
                    || strip_final_line_terminator(&text).ends_with("falso"),
            )
        }
        "cadeia_e_caracter" => Value::Logical(
            arguments[0]
                .text_units()
                .is_some_and(|units| units.len() == 1),
        ),
        "cadeia_para_caracter" => {
            let units = arguments[0]
                .text_units()
                .ok_or_else(|| runtime_error(expression, "esperado um texto"))?;
            if units.len() != 1 {
                return Err(runtime_error(
                    expression,
                    "a cadeia deve conter um caractere",
                ));
            }
            Value::from_unit(units[0])
        }
        "cadeia_para_inteiro" => {
            let text = text_argument(0)?;
            let radix = radix_argument(1)?;
            Value::Integer(parse_radix_integer(&text, radix).map_err(|_| {
                runtime_error(expression, format!("'{text}' não é um inteiro válido"))
            })?)
        }
        "cadeia_para_real" => {
            let text = text_argument(0)?;
            Value::Real(parse_java_double(&text).ok_or_else(|| {
                runtime_error(expression, format!("'{text}' não é um número real válido"))
            })?)
        }
        "cadeia_para_logico" => match text_argument(0)?.as_str() {
            "verdadeiro" => Value::Logical(true),
            "falso" => Value::Logical(false),
            text => {
                return Err(runtime_error(
                    expression,
                    format!("'{text}' não é um valor lógico válido"),
                ));
            }
        },
        "inteiro_e_caracter" => Value::Logical((0..=9).contains(&integer_argument(0)?)),
        "inteiro_para_cadeia" => {
            let value = integer_argument(0)?;
            let radix = radix_argument(1)?;
            let value = i32::try_from(value)
                .map_err(|_| runtime_error(expression, "número fora do limite de inteiro"))?;
            Value::String(integer_to_radix_string(value, radix))
        }
        "inteiro_para_caracter" => {
            let value = integer_argument(0)?;
            let value = u32::try_from(value)
                .ok()
                .filter(|value| *value <= 9)
                .and_then(|value| char::from_digit(value, 10))
                .ok_or_else(|| runtime_error(expression, "o inteiro não representa um dígito"))?;
            Value::Character(value)
        }
        "inteiro_para_logico" => Value::Logical(integer_argument(0)? > 0),
        "inteiro_para_real" => Value::Real(integer_argument(0)? as f64),
        "caracter_e_inteiro" => Value::Logical(
            char::from_u32(character_argument(0)?)
                .is_some_and(|character| is_integer_text(&character.to_string(), 10)),
        ),
        "caracter_e_logico" => Value::Logical(matches!(
            char::from_u32(character_argument(0)?).map(|c| c.to_ascii_lowercase()),
            Some('s' | 'n')
        )),
        "caracter_para_cadeia" => Value::from_units(
            arguments[0]
                .text_units()
                .ok_or_else(|| runtime_error(expression, "esperado um caracter"))?,
        ),
        "caracter_para_inteiro" => Value::Integer(
            char::from_u32(character_argument(0)?)
                .and_then(|character| java_digit(character, 10))
                .map(i64::from)
                .ok_or_else(|| runtime_error(expression, "o caracter não é um dígito"))?,
        ),
        "caracter_para_logico" => {
            match char::from_u32(character_argument(0)?).map(|c| c.to_ascii_lowercase()) {
                Some('s') => Value::Logical(true),
                Some('n') => Value::Logical(false),
                _ => {
                    return Err(runtime_error(
                        expression,
                        "use 'S' ou 'N' para o valor lógico",
                    ));
                }
            }
        }
        "logico_para_cadeia" => Value::String(if logical_argument(0)? {
            "verdadeiro".to_owned()
        } else {
            "falso".to_owned()
        }),
        "logico_para_inteiro" => Value::Integer(i64::from(logical_argument(0)?)),
        "logico_para_caracter" => Value::Character(if logical_argument(0)? { 'S' } else { 'N' }),
        "real_para_cadeia" => Value::String(java_double_to_string(real_argument(0)?)),
        "real_para_inteiro" => Value::Integer(i64::from(java_double_to_int(real_argument(0)?))),
        _ => unreachable!("validated types library function"),
    };
    Ok(Some(value))
}
