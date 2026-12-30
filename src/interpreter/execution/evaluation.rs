use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn evaluate(
        &mut self,
        expression: &Expression,
    ) -> Result<Value, Diagnostic> {
        let value = self.evaluate_inner(expression)?;
        // A stopped function has no value. Unwind before its caller can use it
        // in an operator, assignment, or host call.
        if self.stopped {
            return Err(runtime_error(expression, "execução interrompida"));
        }
        self.validate_string_size(&value, expression)?;
        Ok(value)
    }

    pub(in crate::interpreter) fn evaluate_inner(
        &mut self,
        expression: &Expression,
    ) -> Result<Value, Diagnostic> {
        match &expression.kind {
            ExpressionKind::Integer(_)
            | ExpressionKind::Real(_)
            | ExpressionKind::Logical(_)
            | ExpressionKind::Character(_)
            | ExpressionKind::String(_)
            | ExpressionKind::Utf16Character(_)
            | ExpressionKind::Utf16String(_)
            | ExpressionKind::ArrayLiteral(_)
            | ExpressionKind::Variable(_) => self.evaluate_literal_or_variable(expression),
            ExpressionKind::Unary { .. } | ExpressionKind::Binary { .. } => {
                self.evaluate_operator(expression)
            }
            ExpressionKind::Assign { .. } => self.evaluate_assignment(expression),
            ExpressionKind::Call { .. } => self.evaluate_call(expression),
            ExpressionKind::Index { .. } | ExpressionKind::Member { .. } => {
                self.evaluate_structure(expression)
            }
            ExpressionKind::Postfix { .. } | ExpressionKind::Prefix { .. } => {
                self.evaluate_increment(expression)
            }
        }
    }

    fn evaluate_literal_or_variable(
        &mut self,
        expression: &Expression,
    ) -> Result<Value, Diagnostic> {
        match &expression.kind {
            ExpressionKind::Integer(value) => Ok(Value::Integer(i64::from(*value as i32))),
            ExpressionKind::Real(value) => Ok(Value::Real(*value)),
            ExpressionKind::Logical(value) => Ok(Value::Logical(*value)),
            ExpressionKind::Character(value) => Ok(Value::Character(*value)),
            ExpressionKind::String(value) => Ok(Value::String(value.clone())),
            ExpressionKind::Utf16Character(value) => Ok(Value::Utf16Character(*value)),
            ExpressionKind::Utf16String(value) => Ok(Value::Utf16String(value.clone())),
            ExpressionKind::ArrayLiteral(_) => Err(runtime_error(
                expression,
                "valores entre chaves só podem iniciar vetores e matrizes",
            )),
            ExpressionKind::Variable(name) => self
                .lookup(name)
                .map(|binding| binding.value.borrow().clone())
                .ok_or_else(|| {
                    runtime_error(expression, format!("variável '{name}' não declarada"))
                }),
            _ => unreachable!("expression kind is routed to the matching evaluator"),
        }
    }

    fn evaluate_operator(&mut self, expression: &Expression) -> Result<Value, Diagnostic> {
        match &expression.kind {
            ExpressionKind::Unary { operator, operand } => {
                let value = self.evaluate(operand)?;
                match operator {
                    UnaryOperator::Positive => match value {
                        value @ (Value::Integer(_) | Value::Real(_)) => Ok(value),
                        value => Err(runtime_error(
                            expression,
                            format!(
                                "não é possível aplicar sinal positivo a {}",
                                value.type_name()
                            ),
                        )),
                    },
                    UnaryOperator::Negate => match value {
                        Value::Integer(value) => {
                            Ok(Value::Integer((value as i32).wrapping_neg() as i64))
                        }
                        Value::Real(value) => Ok(Value::Real(-value)),
                        value => Err(runtime_error(
                            expression,
                            format!("não é possível negar {}", value.type_name()),
                        )),
                    },
                    UnaryOperator::Not => Ok(Value::Logical(!value.as_logical(expression)?)),
                    UnaryOperator::BitNot => value
                        .as_integer(expression)
                        .map(|value| Value::Integer(!(value as i32) as i64)),
                }
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let left_value = self.evaluate(left)?;
                if *operator == BinaryOperator::And && !left_value.as_logical(left)? {
                    return Ok(Value::Logical(false));
                }
                if *operator == BinaryOperator::Or && left_value.as_logical(left)? {
                    return Ok(Value::Logical(true));
                }
                let right_value = self.evaluate(right)?;
                evaluate_binary(*operator, left_value, right_value, expression)
            }
            _ => unreachable!("expression kind is routed to the matching evaluator"),
        }
    }

    fn evaluate_assignment(&mut self, expression: &Expression) -> Result<Value, Diagnostic> {
        match &expression.kind {
            ExpressionKind::Assign {
                target,
                operator,
                value,
            } => {
                let target = self.prepare_target(target)?;
                let left = if *operator == AssignmentOperator::Assign {
                    None
                } else {
                    Some(target.value.borrow().clone())
                };
                let right = self.evaluate(value)?;
                let result = if *operator == AssignmentOperator::Assign {
                    right
                } else {
                    let binary = match operator {
                        AssignmentOperator::Add => BinaryOperator::Add,
                        AssignmentOperator::Subtract => BinaryOperator::Subtract,
                        AssignmentOperator::Multiply => BinaryOperator::Multiply,
                        AssignmentOperator::Divide => BinaryOperator::Divide,
                        AssignmentOperator::Assign => unreachable!(),
                    };
                    evaluate_binary(
                        binary,
                        left.expect("compound assignment value"),
                        right,
                        expression,
                    )?
                };
                self.store_target(&target, result.clone(), expression)?;
                Ok(result)
            }
            _ => unreachable!("expression kind is routed to the matching evaluator"),
        }
    }

    fn evaluate_call(&mut self, expression: &Expression) -> Result<Value, Diagnostic> {
        match &expression.kind {
            ExpressionKind::Call { callee, arguments } => {
                let name = callable_name(callee).ok_or_else(|| {
                    runtime_error(expression, "a expressão chamada não é uma função")
                })?;
                if name == "leia" {
                    self.read_into(arguments, expression)?;
                    return Ok(Value::Null);
                }
                if name == crate::language_info::WRITE_NAME {
                    let mut output = Vec::new();
                    let mut output_bytes = 0usize;
                    for argument in arguments {
                        let units = self.evaluate(argument)?.output_units();
                        let mut text_bytes = crate::utf16_byte_len(&units);
                        if output
                            .last()
                            .is_some_and(|unit| (0xD800..=0xDBFF).contains(unit))
                            && units
                                .first()
                                .is_some_and(|unit| (0xDC00..=0xDFFF).contains(unit))
                        {
                            text_bytes = text_bytes.saturating_sub(2);
                        }
                        let next_size = self
                            .output_bytes
                            .checked_add(output_bytes)
                            .and_then(|size| size.checked_add(text_bytes))
                            .ok_or_else(|| {
                                runtime_error(expression, "limite de saída do programa excedido")
                            })?;
                        if next_size > self.output_limit {
                            return Err(runtime_error(
                                expression,
                                format!(
                                    "limite de saída do programa excedido ({} bytes)",
                                    self.output_limit
                                ),
                            ));
                        }
                        output_bytes += text_bytes;
                        output.extend(units);
                    }
                    self.write_output(&output, expression)?;
                    return Ok(Value::Null);
                }
                if name == "limpa" {
                    if !arguments.is_empty() {
                        return Err(runtime_error(expression, "'limpa' não recebe argumentos"));
                    }
                    self.io.clear_output();
                    return Ok(Value::Null);
                }
                if name == "sorteia" {
                    let mut values = Vec::with_capacity(arguments.len());
                    for argument in arguments {
                        values.push(self.evaluate(argument)?);
                    }
                    return self
                        .call_util_builtin("sorteia", &values, expression)?
                        .ok_or_else(|| {
                            runtime_error(expression, "função 'sorteia' não encontrada")
                        });
                }
                if self.functions.contains_key(&name) {
                    return self.call_function(
                        &name,
                        arguments,
                        expression.line,
                        expression.column,
                    );
                }
                if let Some((module, function_name)) = name.rsplit_once('.') {
                    let library =
                        self.resolve_library(module)
                            .map(str::to_owned)
                            .ok_or_else(|| {
                                runtime_error(
                                    expression,
                                    format!("biblioteca '{module}' não incluída"),
                                )
                            })?;
                    let mut values = Vec::with_capacity(arguments.len());
                    for argument in arguments {
                        values.push(self.evaluate(argument)?);
                    }
                    if library == "Matematica" {
                        if let Some(result) = call_math_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Texto" {
                        if let Some(result) = call_text_builtin(
                            function_name,
                            &values,
                            expression,
                            self.string_limit,
                            self.io,
                            &mut self.stopped,
                        )? {
                            return Ok(result);
                        }
                    } else if library == "Tipos" {
                        if let Some(result) =
                            call_types_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Calendario" {
                        if let Some(result) =
                            self.call_calendar_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Arquivos" {
                        if let Some(result) =
                            self.call_files_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Objetos" {
                        if let Some(result) =
                            self.call_objects_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Internet" {
                        if let Some(result) =
                            self.call_internet_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "ServicosWeb" {
                        if let Some(result) =
                            self.call_web_services_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Mouse" {
                        if let Some(result) =
                            self.call_mouse_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Teclado" {
                        if let Some(result) =
                            self.call_keyboard_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Graficos" {
                        if let Some(result) =
                            self.call_graphics_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Sons" {
                        if let Some(result) =
                            self.call_audio_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    } else if library == "Util" {
                        if let Some(result) =
                            self.call_util_builtin(function_name, &values, expression)?
                        {
                            return Ok(result);
                        }
                    }
                    return Err(runtime_error(
                        expression,
                        format!(
                            "função '{function_name}' não encontrada na biblioteca '{library}'"
                        ),
                    ));
                }
                let mut values = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    values.push(self.evaluate(argument)?);
                }
                if let Some(result) = call_math_builtin(&name, &values, expression)? {
                    return Ok(result);
                }
                self.call_function(&name, arguments, expression.line, expression.column)
            }
            _ => unreachable!("expression kind is routed to the matching evaluator"),
        }
    }

    fn evaluate_structure(&mut self, expression: &Expression) -> Result<Value, Diagnostic> {
        match &expression.kind {
            ExpressionKind::Index { target, index } => {
                let array = self.evaluate(target)?;
                let index = self.evaluate(index)?.as_integer(expression)?;
                let Value::Array(values) = array else {
                    return Err(runtime_error(expression, "o valor não é um vetor"));
                };
                let values = values.borrow();
                let index = usize::try_from(index)
                    .map_err(|_| runtime_error(expression, "índice de vetor negativo"))?;
                values
                    .get(index)
                    .map(|value| value.borrow().clone())
                    .ok_or_else(|| runtime_error(expression, "índice de vetor fora do limite"))
            }
            ExpressionKind::Member { target, name } => {
                let ExpressionKind::Variable(module) = &target.kind else {
                    return Err(runtime_error(expression, "biblioteca desconhecida"));
                };
                let library = self.resolve_library(module).ok_or_else(|| {
                    runtime_error(expression, format!("biblioteca '{module}' não incluída"))
                })?;
                if library == "Matematica" && name == "PI" {
                    Ok(Value::Real(PI))
                } else if library == "Calendario" {
                    let value = match name.as_str() {
                        "DIA_DOMINGO" => 1,
                        "DIA_SEGUNDA_FEIRA" => 2,
                        "DIA_TERCA_FEIRA" => 3,
                        "DIA_QUARTA_FEIRA" => 4,
                        "DIA_QUINTA_FEIRA" => 5,
                        "DIA_SEXTA_FEIRA" => 6,
                        "DIA_SABADO" => 7,
                        "MES_JANEIRO" => 1,
                        "MES_FEVEREIRO" => 2,
                        "MES_MARCO" => 3,
                        "MES_ABRIL" => 4,
                        "MES_MAIO" => 5,
                        "MES_JUNHO" => 6,
                        "MES_JULHO" => 7,
                        "MES_AGOSTO" => 8,
                        "MES_SETEMBRO" => 9,
                        "MES_OUTUBRO" => 10,
                        "MES_NOVEMBRO" => 11,
                        "MES_DEZEMBRO" => 12,
                        _ => {
                            return Err(runtime_error(
                                expression,
                                format!("constante '{}.{}' não encontrada", module, name),
                            ));
                        }
                    };
                    Ok(Value::Integer(value))
                } else if library == "Arquivos" {
                    match name.as_str() {
                        "MODO_LEITURA" => Ok(Value::Integer(0)),
                        "MODO_ESCRITA" => Ok(Value::Integer(1)),
                        "MODO_ACRESCENTAR" => Ok(Value::Integer(2)),
                        _ => Err(runtime_error(
                            expression,
                            format!("constante '{}.{}' não encontrada", module, name),
                        )),
                    }
                } else if library == "Objetos" {
                    match name.as_str() {
                        "TIPO_INTEIRO" => Ok(Value::Integer(1)),
                        "TIPO_CADEIA" => Ok(Value::Integer(2)),
                        "TIPO_CARACTER" => Ok(Value::Integer(3)),
                        "TIPO_REAL" => Ok(Value::Integer(4)),
                        "TIPO_LOGICO" => Ok(Value::Integer(5)),
                        "TIPO_OBJETO" => Ok(Value::Integer(6)),
                        "TIPO_VETOR" => Ok(Value::Integer(7)),
                        _ => Err(runtime_error(
                            expression,
                            format!("constante '{}.{}' não encontrada", module, name),
                        )),
                    }
                } else if library == "ServicosWeb" {
                    match name.as_str() {
                        "OBTER" => Ok(Value::Integer(1)),
                        "PUBLICAR" => Ok(Value::Integer(2)),
                        "ATUALIZAR" => Ok(Value::Integer(3)),
                        "EXCLUIR" => Ok(Value::Integer(4)),
                        _ => Err(runtime_error(
                            expression,
                            format!("constante '{}.{}' não encontrada", module, name),
                        )),
                    }
                } else if library == "Mouse" {
                    match name.as_str() {
                        "BOTAO_ESQUERDO" => Ok(Value::Integer(0)),
                        "BOTAO_DIREITO" => Ok(Value::Integer(1)),
                        "BOTAO_MEIO" => Ok(Value::Integer(2)),
                        _ => Err(runtime_error(
                            expression,
                            format!("constante '{}.{}' não encontrada", module, name),
                        )),
                    }
                } else if library == "Teclado" {
                    crate::keyboard::constant_code(name)
                        .map(Value::Integer)
                        .ok_or_else(|| {
                            runtime_error(
                                expression,
                                format!("constante '{}.{}' não encontrada", module, name),
                            )
                        })
                } else if library == "Graficos" {
                    crate::graphics_constants::constant_value(name)
                        .map(Value::Integer)
                        .ok_or_else(|| {
                            runtime_error(
                                expression,
                                format!("constante '{}.{}' não encontrada", module, name),
                            )
                        })
                } else {
                    Err(runtime_error(
                        expression,
                        format!("constante '{}.{}' não encontrada", module, name),
                    ))
                }
            }
            _ => unreachable!("expression kind is routed to the matching evaluator"),
        }
    }

    fn evaluate_increment(&mut self, expression: &Expression) -> Result<Value, Diagnostic> {
        match &expression.kind {
            ExpressionKind::Postfix { target, operator }
            | ExpressionKind::Prefix { target, operator } => {
                let is_prefix = matches!(&expression.kind, ExpressionKind::Prefix { .. });
                let target = self.prepare_target(target)?;
                let old = target.value.borrow().clone();
                let amount = match operator {
                    PostfixOperator::Increment => 1,
                    PostfixOperator::Decrement => -1,
                };
                let new = match old.clone() {
                    Value::Integer(value) => {
                        Value::Integer((value as i32).wrapping_add(amount as i32) as i64)
                    }
                    Value::Real(value) => Value::Real(value + amount as f64),
                    value => {
                        return Err(runtime_error(
                            expression,
                            format!(
                                "não é possível alterar {} com incremento",
                                value.type_name()
                            ),
                        ));
                    }
                };
                self.store_target(&target, new.clone(), expression)?;
                if is_prefix { Ok(new) } else { Ok(old) }
            }
            _ => unreachable!("expression kind is routed to the matching evaluator"),
        }
    }
}
