use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_audio_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = name.to_owned();
        let (arity, returns_integer) = match function_name.as_str() {
            "carregar_som" => (1, true),
            "liberar_som" | "pausar_som" | "interromper_som" | "definir_volume" => (1, false),
            "reproduzir_som" => (2, true),
            "obter_tamanho_musica" | "obter_posicao_atual_musica" | "obter_volume_reproducao" => {
                (1, true)
            }
            "obter_volume" => (0, true),
            "definir_posicao_atual_musica" | "definir_volume_reproducao" => (2, false),
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'Sons.{name}' espera {arity} argumento(s)"),
            ));
        }
        let host_arguments = arguments
            .iter()
            .map(|value| Self::value_to_host(value, expression, 0))
            .collect::<Result<Vec<_>, _>>()?;
        let result = self
            .io
            .portugol_audio_utf16(&function_name, &host_arguments)
            .map_err(|message| runtime_error(expression, message))?;
        let value = match (returns_integer, result) {
            (true, HostValue::Integer(value)) => Value::Integer(value as i32 as i64),
            (false, HostValue::Null) => Value::Null,
            (true, _) => {
                return Err(runtime_error(
                    expression,
                    format!("a função 'Sons.{name}' não retornou um inteiro"),
                ));
            }
            (false, _) => {
                return Err(runtime_error(
                    expression,
                    format!("a função 'Sons.{name}' não retornou vazio"),
                ));
            }
        };
        Ok(Some(value))
    }
}
