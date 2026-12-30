use super::*;

pub(in crate::interpreter) fn call_math_builtin(
    name: &str,
    arguments: &[Value],
    expression: &Expression,
) -> Result<Option<Value>, Diagnostic> {
    let function_name = name
        .rsplit_once('.')
        .map(|(_, function)| function)
        .unwrap_or(name)
        .to_ascii_lowercase();
    let arity = match function_name.as_str() {
        "potencia" | "raiz" | "arredondar" | "logaritmo" | "maior_numero" | "menor_numero" => 2,
        "seno" | "cosseno" | "tangente" | "valor_absoluto" => 1,
        _ => return Ok(None),
    };
    if arguments.len() != arity {
        return Err(runtime_error(
            expression,
            format!("a função '{name}' espera {arity} argumento(s)"),
        ));
    }
    let first = arguments[0].as_number(expression)?;
    let second = if arity == 2 {
        arguments[1].as_number(expression)?
    } else {
        0.0
    };
    let value = match function_name.as_str() {
        "potencia" => first.powf(second),
        "raiz" => first.powf(1.0 / second),
        "arredondar" => {
            let places = arguments[1].as_integer(expression)?.max(0);
            let places = i32::try_from(places).unwrap_or(i32::MAX);
            let factor = 10_f64.powi(places);
            let scaled = first * factor;
            let floor = scaled.floor();
            let rounded = if scaled - floor >= 0.5 {
                floor + 1.0
            } else {
                floor
            };
            java_double_to_long(rounded) as f64 / factor
        }
        "logaritmo" => first.log(second),
        "seno" => first.sin(),
        "cosseno" => first.cos(),
        "tangente" => first.tan(),
        "valor_absoluto" => first.abs(),
        "maior_numero" if first.is_nan() || second.is_nan() => f64::NAN,
        "maior_numero" if first == 0.0 && second == 0.0 => {
            if first.is_sign_positive() || second.is_sign_positive() {
                0.0
            } else {
                -0.0
            }
        }
        "maior_numero" => first.max(second),
        "menor_numero" if first.is_nan() || second.is_nan() => f64::NAN,
        "menor_numero" if first == 0.0 && second == 0.0 => {
            if first.is_sign_negative() || second.is_sign_negative() {
                -0.0
            } else {
                0.0
            }
        }
        "menor_numero" => first.min(second),
        _ => unreachable!(),
    };
    Ok(Some(Value::Real(value)))
}
