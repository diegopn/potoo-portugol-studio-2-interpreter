use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_internet_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = name.to_owned();
        let arity = match function_name.as_str() {
            "definir_tempo_limite" | "obter_texto" => 1,
            "baixar_imagem" => 2,
            "endereco_disponivel" => 1,
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'Internet.{name}' espera {arity} argumento(s)"),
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

        let value = match function_name.as_str() {
            "definir_tempo_limite" => {
                let timeout = u64::try_from(arguments[0].as_integer(expression)?)
                    .ok()
                    .filter(|timeout| (1..=30_000).contains(timeout))
                    .ok_or_else(|| {
                        runtime_error(
                            expression,
                            "o tempo limite deve estar entre 1 e 30000 milissegundos",
                        )
                    })?;
                self.internet_timeout_millis = timeout;
                Value::Null
            }
            "obter_texto" => {
                let url = text_argument(0)?;
                let response = self.send_http_request(
                    "GET",
                    &url,
                    Vec::new(),
                    Vec::new(),
                    self.internet_timeout_millis,
                    expression,
                )?;
                if !(200..300).contains(&response.status) {
                    return Err(runtime_error(
                        expression,
                        format!(
                            "não foi possível obter o conteúdo de '{url}' (HTTP {})",
                            response.status
                        ),
                    ));
                }
                let text = decode_http_text(&response.headers, &response.body)
                    .map_err(|message| runtime_error(expression, message))?;
                if text.is_empty() {
                    return Err(runtime_error(
                        expression,
                        format!("o endereço '{url}' não tem conteúdo"),
                    ));
                }
                if text.len() > self.string_limit {
                    return Err(runtime_error(
                        expression,
                        "a resposta excede o limite de texto",
                    ));
                }
                Value::String(text)
            }
            "baixar_imagem" => {
                let url = text_argument(0)?;
                let path = text_argument(1)?;
                let head = self.send_http_request(
                    "HEAD",
                    &url,
                    Vec::new(),
                    Vec::new(),
                    self.internet_timeout_millis,
                    expression,
                )?;
                if !(200..300).contains(&head.status) {
                    return Err(runtime_error(
                        expression,
                        format!(
                            "não foi possível obter a imagem de '{url}' (HTTP {})",
                            head.status
                        ),
                    ));
                }
                let content_type = head
                    .headers
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case("content-type"))
                    .map(|(_, value)| {
                        value
                            .split(';')
                            .next()
                            .unwrap_or(value)
                            .trim()
                            .to_ascii_lowercase()
                    })
                    .unwrap_or_default();
                let extension = match content_type.as_str() {
                    "image/jpeg" | "image/jpg" => "jpg",
                    "image/png" => "png",
                    _ => return Err(runtime_error(expression, "formato de imagem não suportado")),
                };
                let response = self.send_http_request(
                    "GET",
                    &url,
                    Vec::new(),
                    Vec::new(),
                    self.internet_timeout_millis,
                    expression,
                )?;
                if !(200..300).contains(&response.status) {
                    return Err(runtime_error(
                        expression,
                        format!(
                            "não foi possível obter a imagem de '{url}' (HTTP {})",
                            response.status
                        ),
                    ));
                }
                let valid_signature = match extension {
                    "jpg" => response.body.starts_with(&[0xff, 0xd8, 0xff]),
                    "png" => response.body.starts_with(b"\x89PNG\r\n\x1a\n"),
                    _ => false,
                };
                if !valid_signature {
                    return Err(runtime_error(
                        expression,
                        "a resposta não corresponde ao formato de imagem anunciado",
                    ));
                }
                let target = format!("{path}.{extension}");
                self.io
                    .portugol_file_write_image(
                        &target,
                        &response.body,
                        if extension == "jpg" { "jpeg" } else { "png" },
                    )
                    .map_err(|message| runtime_error(expression, message))?;
                let handle = self
                    .call_graphics_builtin(
                        "carregar_imagem",
                        &[Value::String(target.clone())],
                        expression,
                    )?
                    .and_then(|value| match value {
                        Value::Integer(handle) => Some(handle),
                        _ => None,
                    })
                    .ok_or_else(|| {
                        runtime_error(expression, "não foi possível decodificar a imagem")
                    })?;
                let save = self.call_graphics_builtin(
                    "salvar_imagem",
                    &[Value::Integer(handle), Value::String(target)],
                    expression,
                );
                let release = self.call_graphics_builtin(
                    "liberar_imagem",
                    &[Value::Integer(handle)],
                    expression,
                );
                save?;
                release?;
                Value::String(extension.to_owned())
            }
            "endereco_disponivel" => {
                let url = text_argument(0)?;
                match self.send_http_request(
                    "HEAD",
                    &url,
                    Vec::new(),
                    Vec::new(),
                    self.internet_timeout_millis,
                    expression,
                ) {
                    Ok(response) => {
                        let empty = response
                            .headers
                            .iter()
                            .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
                            .and_then(|(_, value)| value.parse::<u64>().ok())
                            == Some(0);
                        Value::Logical(response.status != 404 && !empty)
                    }
                    Err(_) => Value::Logical(false),
                }
            }
            _ => unreachable!("validated Internet function"),
        };
        Ok(Some(value))
    }
}
