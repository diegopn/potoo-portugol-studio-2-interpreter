use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_keyboard_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = name.to_owned();
        let arity = match function_name.as_str() {
            "tecla_pressionada" | "caracter_tecla" => 1,
            "alguma_tecla_pressionada" | "ler_tecla" => 0,
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'Teclado.{name}' espera {arity} argumento(s)"),
            ));
        }
        let value = match function_name.as_str() {
            "tecla_pressionada" => {
                let key = arguments[0].as_integer(expression)?;
                Value::Logical(
                    self.io
                        .portugol_key_pressed(key)
                        .map_err(|message| runtime_error(expression, message))?,
                )
            }
            "alguma_tecla_pressionada" => Value::Logical(
                self.io
                    .portugol_any_key_pressed()
                    .map_err(|message| runtime_error(expression, message))?,
            ),
            "ler_tecla" => Value::Integer(
                self.io
                    .portugol_read_key()
                    .map_err(|message| runtime_error(expression, message))? as i32
                    as i64,
            ),
            "caracter_tecla" => {
                let key = arguments[0].as_integer(expression)? as u16;
                Value::Character(char::from_u32(u32::from(key)).ok_or_else(|| {
                    runtime_error(expression, "surrogate UTF-16 não pode ser representado")
                })?)
            }
            _ => unreachable!("validated Teclado function"),
        };
        Ok(Some(value))
    }
}
