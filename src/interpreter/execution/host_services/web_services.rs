use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_web_services_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = name.to_owned();
        let arity = match function_name.as_str() {
            "obter_dados" | "excluir_dados" | "abrir_conexao" | "adicionar_parametros" => 1,
            "publicar_dados" | "atualizar_dados" | "adicionar_cabecalho" => 2,
            "fazer_requisicao" => 1,
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'ServicosWeb.{name}' espera {arity} argumento(s)"),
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
            "obter_dados" | "excluir_dados" | "publicar_dados" | "atualizar_dados" => {
                let method = match function_name.as_str() {
                    "obter_dados" => "GET",
                    "excluir_dados" => "DELETE",
                    "publicar_dados" => "POST",
                    _ => "PUT",
                };
                let body = if matches!(method, "POST" | "PUT") {
                    text_argument(1)?.into_bytes()
                } else {
                    Vec::new()
                };
                let response = self.send_http_request(
                    method,
                    &text_argument(0)?,
                    json_http_headers(),
                    body,
                    self.internet_timeout_millis,
                    expression,
                )?;
                Value::String(web_service_response(response, expression)?)
            }
            "abrir_conexao" => {
                self.custom_http_request = Some(CustomHttpRequest {
                    url: text_argument(0)?,
                    headers: json_http_headers(),
                    body: Vec::new(),
                });
                Value::Null
            }
            "adicionar_cabecalho" => {
                let request = self.custom_http_request.as_mut().ok_or_else(|| {
                    runtime_error(expression, "abra uma conexão antes de adicionar cabeçalhos")
                })?;
                request.headers.push((text_argument(0)?, text_argument(1)?));
                Value::Null
            }
            "adicionar_parametros" => {
                let request = self.custom_http_request.as_mut().ok_or_else(|| {
                    runtime_error(expression, "abra uma conexão antes de adicionar parâmetros")
                })?;
                request.body = text_argument(0)?.into_bytes();
                Value::Null
            }
            "fazer_requisicao" => {
                let method = match arguments[0].as_integer(expression)? {
                    1 => "GET",
                    2 => "POST",
                    3 => "PUT",
                    4 => "DELETE",
                    _ => return Ok(Some(Value::String(String::new()))),
                };
                let request = self.custom_http_request.clone().ok_or_else(|| {
                    runtime_error(expression, "abra uma conexão antes de fazer a requisição")
                })?;
                let response = self.send_http_request(
                    method,
                    &request.url,
                    request.headers.clone(),
                    if matches!(method, "POST" | "PUT") {
                        request.body.clone()
                    } else {
                        Vec::new()
                    },
                    self.internet_timeout_millis,
                    expression,
                )?;
                Value::String(web_service_response(response, expression)?)
            }
            _ => unreachable!("validated ServicosWeb function"),
        };
        Ok(Some(value))
    }
}
