use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_files_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = name.to_owned();
        let arity = match function_name.as_str() {
            "abrir_arquivo" | "escrever_linha" => 2,
            "fechar_arquivo" | "fim_arquivo" | "ler_linha" | "arquivo_existe"
            | "apagar_arquivo" | "criar_pasta" => 1,
            "substituir_texto" => 4,
            "listar_pastas" | "listar_arquivos" => 2,
            "selecionar_arquivo" => 2,
            "listar_arquivos_por_tipo" => 3,
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'Arquivos.{name}' espera {arity} argumento(s)"),
            ));
        }
        let text_argument = |index: usize| -> Result<String, Diagnostic> {
            match &arguments[index] {
                Value::String(value) => Ok(value.clone()),
                Value::Character(value) => Ok(value.to_string()),
                value => Err(runtime_error(
                    expression,
                    format!("esperado um texto, recebido {}", value.type_name()),
                )),
            }
        };
        let handle_argument = |index: usize| arguments[index].as_integer(expression);
        let host_error = |message: String| {
            runtime_error(expression, format!("falha em 'Arquivos.{name}': {message}"))
        };

        let value = match function_name.as_str() {
            "abrir_arquivo" => {
                let path = text_argument(0)?;
                let mode = match arguments[1].as_integer(expression)? {
                    0 => crate::FileAccessMode::Read,
                    1 => crate::FileAccessMode::Write,
                    2 => crate::FileAccessMode::Append,
                    _ => return Err(runtime_error(expression, "modo de acesso inválido")),
                };
                Value::Integer(
                    self.io
                        .portugol_file_open(&path, mode)
                        .map_err(host_error)? as i32 as i64,
                )
            }
            "fechar_arquivo" => {
                self.io
                    .portugol_file_close(handle_argument(0)?)
                    .map_err(host_error)?;
                Value::Null
            }
            "fim_arquivo" => Value::Logical(
                self.io
                    .portugol_file_is_eof(handle_argument(0)?)
                    .map_err(host_error)?,
            ),
            "ler_linha" => Value::String(
                self.io
                    .portugol_file_read_line(handle_argument(0)?)
                    .map_err(host_error)?,
            ),
            "escrever_linha" => {
                let line = text_argument(0)?;
                self.io
                    .portugol_file_write_line(handle_argument(1)?, &line)
                    .map_err(host_error)?;
                Value::Null
            }
            "substituir_texto" => {
                let path = text_argument(0)?;
                let search = text_argument(1)?;
                let replacement = text_argument(2)?;
                let only_first = arguments[3].as_logical(expression)?;
                self.io
                    .portugol_file_replace_text(&path, &search, &replacement, only_first)
                    .map_err(host_error)?;
                Value::Null
            }
            "arquivo_existe" => Value::Logical(
                self.io
                    .portugol_file_exists(&text_argument(0)?)
                    .map_err(host_error)?,
            ),
            "apagar_arquivo" => {
                self.io
                    .portugol_file_delete(&text_argument(0)?)
                    .map_err(host_error)?;
                Value::Null
            }
            "selecionar_arquivo" => {
                let extensions = string_array(&arguments[0], expression)?;
                let allow_all = arguments[1].as_logical(expression)?;
                Value::String(
                    self.io
                        .portugol_file_select(&extensions, allow_all)
                        .map_err(host_error)?
                        .unwrap_or_default(),
                )
            }
            "listar_pastas" => {
                let path = text_argument(0)?;
                let directories = self
                    .io
                    .portugol_list_directories(&path)
                    .map_err(host_error)?;
                set_string_array(&arguments[1], &directories, self.string_limit, expression)?;
                Value::Null
            }
            "listar_arquivos" => {
                let path = text_argument(0)?;
                let files = self
                    .io
                    .portugol_list_files(&path, None)
                    .map_err(host_error)?;
                set_string_array(&arguments[1], &files, self.string_limit, expression)?;
                Value::Null
            }
            "listar_arquivos_por_tipo" => {
                let path = text_argument(0)?;
                let extensions = string_array(&arguments[2], expression)?;
                let files = self
                    .io
                    .portugol_list_files(&path, Some(&extensions))
                    .map_err(host_error)?;
                set_string_array(&arguments[1], &files, self.string_limit, expression)?;
                Value::Null
            }
            "criar_pasta" => {
                self.io
                    .portugol_create_directory(&text_argument(0)?)
                    .map_err(host_error)?;
                Value::Null
            }
            _ => unreachable!("validated file library function"),
        };
        Ok(Some(value))
    }
}
