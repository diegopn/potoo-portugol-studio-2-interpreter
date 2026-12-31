use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_function(
        &mut self,
        name: &str,
        arguments: &[Expression],
        line: usize,
        column: usize,
    ) -> Result<Value, Diagnostic> {
        let (function, prepared_arguments) =
            self.resolve_function(name, arguments, line, column)?;
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(Diagnostic::new(
                DiagnosticKind::Runtime,
                "limite de chamadas recursivas excedido",
                line,
                column,
            ));
        }

        let mut parameter_bindings = Vec::with_capacity(arguments.len());
        for (parameter, argument) in function.parameters.iter().zip(prepared_arguments) {
            let value = match argument {
                PreparedArgument::Target { .. } => {
                    unreachable!("arguments are resolved before binding")
                }
                PreparedArgument::Value {
                    value, dimensions, ..
                } if dimensions > 0 => Rc::new(RefCell::new(value)),
                PreparedArgument::Value { value, .. } => Rc::new(RefCell::new(value.coerce_to(
                    parameter.ty,
                    &Expression {
                        kind: ExpressionKind::Variable(parameter.name.clone()),
                        line,
                        column,
                    },
                )?)),
                PreparedArgument::Reference { value, .. } => value,
            };
            parameter_bindings.push((
                parameter.name.clone(),
                Binding {
                    ty: parameter.ty,
                    dimensions: parameter.dimensions,
                    is_constant: false,
                    value,
                },
            ));
        }

        self.call_depth += 1;
        self.scopes.push(HashMap::new());
        self.function_scope_indices.push(self.scopes.len() - 1);
        let setup = (|| {
            let function_scope = self.scopes.last_mut().expect("function scope");
            for (name, binding) in parameter_bindings {
                function_scope.insert(name, binding);
            }
            let flow = self.execute_statement(&function.body)?;
            let value = match flow {
                Flow::Return(value) => value,
                Flow::Normal => Value::Null,
                Flow::Stop => {
                    self.stopped = true;
                    return Ok(Value::Null);
                }
                Flow::Break => {
                    return Err(Diagnostic::new(
                        DiagnosticKind::Runtime,
                        "'pare' não pode aparecer fora de um laço ou 'escolha'",
                        function.line,
                        function.column,
                    ));
                }
            };
            match function.return_type {
                Some(ty) => value.coerce_to(
                    ty,
                    &Expression {
                        kind: ExpressionKind::Variable(function.name.clone()),
                        line: function.line,
                        column: function.column,
                    },
                ),
                None if matches!(value, Value::Null) => Ok(value),
                None => Err(Diagnostic::new(
                    DiagnosticKind::Runtime,
                    format!(
                        "a função vazia '{}' não pode retornar um valor",
                        function.name
                    ),
                    function.line,
                    function.column,
                )),
            }
        })();
        self.function_scope_indices.pop();
        self.scopes.pop();
        self.call_depth -= 1;
        setup
    }

    pub(in crate::interpreter) fn resolve_function(
        &mut self,
        name: &str,
        arguments: &[Expression],
        line: usize,
        column: usize,
    ) -> Result<(Rc<Function>, Vec<PreparedArgument>), Diagnostic> {
        let Some(functions) = self.functions.get(name) else {
            return Err(Diagnostic::new(
                DiagnosticKind::Runtime,
                format!("função '{name}' não encontrada"),
                line,
                column,
            ));
        };
        let candidates: Vec<_> = functions
            .iter()
            .filter(|function| function.parameters.len() == arguments.len())
            .cloned()
            .collect();
        if candidates.is_empty() {
            let expected = self.functions[name]
                .iter()
                .map(|function| function.parameters.len().to_string())
                .collect::<Vec<_>>()
                .join(" ou ");
            return Err(Diagnostic::new(
                DiagnosticKind::Runtime,
                format!(
                    "a função '{name}' espera {expected} argumento(s), recebeu {}",
                    arguments.len()
                ),
                line,
                column,
            ));
        }

        let mut prepared_arguments = Vec::with_capacity(arguments.len());
        for (index, argument) in arguments.iter().enumerate() {
            let may_reference = candidates
                .iter()
                .any(|function| function.parameters[index].by_reference);
            if may_reference
                && matches!(
                    argument.kind,
                    ExpressionKind::Variable(_) | ExpressionKind::Index { .. }
                )
            {
                let target = self.prepare_target(argument)?;
                let snapshot = candidates
                    .iter()
                    .any(|function| !function.parameters[index].by_reference)
                    .then(|| target.value.borrow().clone());
                prepared_arguments.push(PreparedArgument::Target {
                    value: target.value,
                    snapshot,
                    ty: target.ty,
                    dimensions: target.dimensions,
                    is_constant: target.is_constant,
                });
            } else {
                let dimensions = self.target_dimensions(argument)?;
                let value = self.evaluate(argument)?;
                let ty = if dimensions > 0 {
                    self.target_type(argument)?
                } else {
                    value_type(&value).ok_or_else(|| {
                        runtime_error(
                            argument,
                            "uma função sem retorno não pode ser usada como valor",
                        )
                    })?
                };
                prepared_arguments.push(PreparedArgument::Value {
                    value,
                    ty,
                    dimensions,
                });
            }
        }

        let mut best_match: Option<(u32, Rc<Function>)> = None;
        let mut ambiguous = false;
        for function in candidates {
            let mut score = 0_u32;
            let mut compatible = true;
            for (parameter, argument) in function.parameters.iter().zip(&prepared_arguments) {
                let argument_score = match argument {
                    PreparedArgument::Target {
                        ty,
                        dimensions,
                        is_constant,
                        ..
                    } if parameter.by_reference
                        && !is_constant
                        && *ty == parameter.ty
                        && *dimensions == parameter.dimensions =>
                    {
                        Some(0)
                    }
                    PreparedArgument::Target { ty, dimensions, .. }
                        if !parameter.by_reference && *dimensions == parameter.dimensions =>
                    {
                        if *ty == parameter.ty {
                            Some(0)
                        } else if *ty == Type::Integer && parameter.ty == Type::Real {
                            Some(1)
                        } else {
                            None
                        }
                    }
                    PreparedArgument::Reference { ty, dimensions, .. }
                        if parameter.by_reference
                            && *ty == parameter.ty
                            && *dimensions == parameter.dimensions =>
                    {
                        Some(0)
                    }
                    PreparedArgument::Value {
                        value,
                        ty,
                        dimensions,
                    } if !parameter.by_reference && *dimensions == parameter.dimensions => {
                        if *dimensions > 0 && !matches!(value, Value::Array(_)) {
                            None
                        } else if *ty == parameter.ty {
                            Some(0)
                        } else if *ty == Type::Integer && parameter.ty == Type::Real {
                            Some(1)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(argument_score) = argument_score {
                    score += argument_score;
                } else {
                    compatible = false;
                    break;
                }
            }
            if compatible {
                match best_match.as_ref().map(|(best_score, _)| *best_score) {
                    None => {
                        best_match = Some((score, function));
                        ambiguous = false;
                    }
                    Some(best_score) if score < best_score => {
                        best_match = Some((score, function));
                        ambiguous = false;
                    }
                    Some(best_score) if score == best_score => ambiguous = true,
                    Some(_) => {}
                }
            }
        }
        let Some((_, function)) = best_match else {
            return Err(Diagnostic::new(
                DiagnosticKind::Runtime,
                format!("nenhuma assinatura da função '{name}' aceita estes argumentos"),
                line,
                column,
            ));
        };
        if ambiguous {
            return Err(Diagnostic::new(
                DiagnosticKind::Runtime,
                format!("chamada ambígua para a função '{name}'"),
                line,
                column,
            ));
        }
        let prepared_arguments = prepared_arguments
            .into_iter()
            .zip(&function.parameters)
            .map(|(argument, parameter)| match argument {
                PreparedArgument::Target {
                    value,
                    ty,
                    dimensions,
                    ..
                } if parameter.by_reference => PreparedArgument::Reference {
                    value,
                    ty,
                    dimensions,
                },
                PreparedArgument::Target {
                    snapshot,
                    ty,
                    dimensions,
                    ..
                } => PreparedArgument::Value {
                    value: snapshot.expect("value parameter has a snapshot"),
                    ty,
                    dimensions,
                },
                argument => argument,
            })
            .collect();
        Ok((function, prepared_arguments))
    }

    pub(in crate::interpreter) fn target_dimensions(
        &self,
        target: &Expression,
    ) -> Result<usize, Diagnostic> {
        match &target.kind {
            ExpressionKind::Variable(name) => self
                .lookup(name)
                .map(|binding| binding.dimensions)
                .ok_or_else(|| runtime_error(target, format!("variável '{name}' não declarada"))),
            ExpressionKind::Index { target, .. } => {
                Ok(self.target_dimensions(target)?.saturating_sub(1))
            }
            _ => Ok(0),
        }
    }

    pub(in crate::interpreter) fn lookup(&self, name: &str) -> Option<&Binding> {
        let function_scope = self.function_scope_indices.last().copied().unwrap_or(0);
        self.scopes[function_scope..]
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .or_else(|| self.scopes.first().and_then(|scope| scope.get(name)))
    }

    pub(in crate::interpreter) fn resolve_library(&self, module: &str) -> Option<&str> {
        self.libraries
            .iter()
            .find(|library| library.name == module || library.alias.as_deref() == Some(module))
            .map(|library| library.name.as_str())
    }
}
