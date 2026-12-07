use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_util_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = name.to_owned();
        let arity = match function_name.as_str() {
            "numero_elementos" | "numero_linhas" | "numero_colunas" | "aguarde" => 1,
            "sorteia" => 2,
            "tempo_decorrido" | "obter_diretorio_usuario" => 0,
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'Util.{name}' espera {arity} argumento(s)"),
            ));
        }

        let integer_argument = |index: usize| arguments[index].as_integer(expression);
        let value = match function_name.as_str() {
            "numero_elementos" => {
                let Value::Array(values) = &arguments[0] else {
                    return Err(runtime_error(expression, "esperado um vetor"));
                };
                Value::Integer(values.borrow().len() as i32 as i64)
            }
            "numero_linhas" => {
                let Value::Array(rows) = &arguments[0] else {
                    return Err(runtime_error(expression, "esperada uma matriz"));
                };
                if let Some(first_row) = rows.borrow().first()
                    && !matches!(&*first_row.borrow(), Value::Array(_))
                {
                    return Err(runtime_error(expression, "esperada uma matriz"));
                }
                Value::Integer(rows.borrow().len() as i32 as i64)
            }
            "numero_colunas" => {
                let Value::Array(rows) = &arguments[0] else {
                    return Err(runtime_error(expression, "esperada uma matriz"));
                };
                let rows = rows.borrow();
                let first_row = rows
                    .first()
                    .ok_or_else(|| runtime_error(expression, "matriz sem linhas"))?
                    .borrow();
                let Value::Array(columns) = &*first_row else {
                    return Err(runtime_error(expression, "esperada uma matriz"));
                };
                let columns = columns.borrow().len();
                Value::Integer(columns as i32 as i64)
            }
            "sorteia" => {
                let minimum = integer_argument(0)?;
                let maximum = integer_argument(1)?;
                if minimum > maximum {
                    return Err(runtime_error(
                        expression,
                        "o limite inferior não pode ser maior que o limite superior",
                    ));
                }
                if minimum == maximum {
                    return Err(runtime_error(
                        expression,
                        "os limites inferior e superior não podem ser iguais",
                    ));
                }
                let minimum = minimum as i32;
                let bound = (maximum as i32).wrapping_add(1).wrapping_sub(minimum);
                if bound <= 0 {
                    return Err(runtime_error(
                        expression,
                        "limite aleatório fora do intervalo",
                    ));
                }
                Value::Integer(i64::from(
                    minimum.wrapping_add(self.next_random_bounded(bound)),
                ))
            }
            "aguarde" => {
                let delay = u64::try_from(integer_argument(0)?)
                    .map_err(|_| runtime_error(expression, "o intervalo de espera é negativo"))?;
                let remaining_wait = self.wait_limit_millis.saturating_sub(self.wait_millis_used);
                if delay > remaining_wait {
                    return Err(runtime_error(
                        expression,
                        format!(
                            "intervalo excede o limite de espera restante ({remaining_wait} ms)"
                        ),
                    ));
                }
                self.wait_millis_used += delay;
                self.io
                    .wait(Duration::from_millis(delay))
                    .map_err(|message| runtime_error(expression, message))?;
                Value::Null
            }
            "tempo_decorrido" => {
                let elapsed = SystemTime::now()
                    .duration_since(self.util_start_time)
                    .unwrap_or_default()
                    .as_millis() as i32;
                Value::Integer(i64::from(elapsed))
            }
            "obter_diretorio_usuario" => {
                let path = std::env::var_os("HOME")
                    .or_else(|| std::env::var_os("USERPROFILE"))
                    .map(std::path::PathBuf::from)
                    .ok_or_else(|| {
                        runtime_error(expression, "diretório do usuário indisponível")
                    })?;
                let path = if path.is_absolute() {
                    path
                } else {
                    std::env::current_dir()
                        .map_err(|error| runtime_error(expression, error.to_string()))?
                        .join(path)
                };
                Value::String(path.to_string_lossy().into_owned())
            }
            _ => unreachable!("validated utility function"),
        };
        Ok(Some(value))
    }
}
