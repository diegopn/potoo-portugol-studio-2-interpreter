use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_calendar_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = name.to_owned();
        let arity = match function_name.as_str() {
            "dia_mes_atual" | "dia_semana_atual" | "mes_atual" | "ano_atual" | "minuto_atual"
            | "segundo_atual" | "milisegundo_atual" => 0,
            "hora_atual" => 1,
            "dia_semana_completo" | "dia_semana_curto" | "dia_semana_abreviado" => 3,
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'Calendario.{name}' espera {arity} argumento(s)"),
            ));
        }

        let value = match function_name.as_str() {
            "dia_semana_completo" | "dia_semana_curto" | "dia_semana_abreviado" => {
                let day = arguments[0].as_integer(expression)?;
                let day = usize::try_from(day)
                    .ok()
                    .and_then(|day| day.checked_sub(1))
                    .filter(|day| *day < 7)
                    .ok_or_else(|| {
                        runtime_error(
                            expression,
                            format!("'{day}' não corresponde a um dia da semana válido"),
                        )
                    })?;
                let names: [&str; 7] = match function_name.as_str() {
                    "dia_semana_completo" => [
                        "Domingo",
                        "Segunda-Feira",
                        "Terça-Feira",
                        "Quarta-Feira",
                        "Quinta-Feira",
                        "Sexta-Feira",
                        "Sabado",
                    ],
                    "dia_semana_curto" => [
                        "Domingo", "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sabado",
                    ],
                    _ => ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sab"],
                };
                let uppercase = arguments[1].as_logical(expression)?;
                let lowercase = arguments[2].as_logical(expression)?;
                let name = names[day];
                Value::String(if uppercase {
                    name.to_uppercase()
                } else if lowercase {
                    name.to_lowercase()
                } else {
                    name.to_owned()
                })
            }
            _ => {
                let now = self
                    .io
                    .calendar_now()
                    .map_err(|message| runtime_error(expression, message))?;
                let field = match function_name.as_str() {
                    "dia_mes_atual" => i64::from(now.day),
                    "dia_semana_atual" => i64::from(now.weekday),
                    "mes_atual" => i64::from(now.month),
                    "ano_atual" => i64::from(now.year),
                    "hora_atual" => {
                        let twelve_hour = arguments[0].as_logical(expression)?;
                        i64::from(if twelve_hour { now.hour % 12 } else { now.hour })
                    }
                    "minuto_atual" => i64::from(now.minute),
                    "segundo_atual" => i64::from(now.second),
                    "milisegundo_atual" => i64::from(now.millisecond),
                    _ => unreachable!("validated calendar function"),
                };
                Value::Integer(field)
            }
        };
        Ok(Some(value))
    }
}
