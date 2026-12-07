use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_mouse_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = name.to_owned();
        let arity = match function_name.as_str() {
            "botao_pressionado" => 1,
            "algum_botao_pressionado"
            | "ler_botao"
            | "posicao_x"
            | "posicao_y"
            | "ocultar_cursor"
            | "exibir_cursor" => 0,
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'Mouse.{name}' espera {arity} argumento(s)"),
            ));
        }
        let value = match function_name.as_str() {
            "botao_pressionado" => {
                let button = arguments[0].as_integer(expression)?;
                if !(0..=2).contains(&button) {
                    return Err(runtime_error(
                        expression,
                        format!("o código '{button}' não é um botão do mouse válido"),
                    ));
                }
                Value::Logical(
                    self.io
                        .portugol_mouse_button_pressed(button)
                        .map_err(|message| runtime_error(expression, message))?,
                )
            }
            "algum_botao_pressionado" => Value::Logical(
                self.io
                    .portugol_any_mouse_button_pressed()
                    .map_err(|message| runtime_error(expression, message))?,
            ),
            "ler_botao" => Value::Integer(
                self.io
                    .portugol_read_mouse_button()
                    .map_err(|message| runtime_error(expression, message))? as i32
                    as i64,
            ),
            "posicao_x" | "posicao_y" => {
                let (x, y) = self
                    .io
                    .portugol_mouse_position()
                    .map_err(|message| runtime_error(expression, message))?;
                Value::Integer((if function_name == "posicao_x" { x } else { y }) as i32 as i64)
            }
            "ocultar_cursor" | "exibir_cursor" => {
                self.io
                    .portugol_mouse_set_cursor_visible(function_name == "exibir_cursor")
                    .map_err(|message| runtime_error(expression, message))?;
                Value::Null
            }
            _ => unreachable!("validated Mouse function"),
        };
        Ok(Some(value))
    }
}
