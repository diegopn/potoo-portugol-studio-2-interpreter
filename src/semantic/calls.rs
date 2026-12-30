use super::*;

impl<'a> Analyzer<'a> {
    pub(super) fn call(
        &mut self,
        name: &str,
        arguments: &[Expression],
        expression: &Expression,
    ) -> Result<ValueType, Vec<Diagnostic>> {
        if name == crate::language_info::WRITE_NAME {
            if arguments.is_empty() {
                return Err(vec![self.error_at(
                    DiagnosticKind::Type,
                    "'escreva' precisa receber ao menos um argumento",
                    expression.line,
                    expression.column,
                )]);
            }
            for argument in arguments {
                if self.expression(argument)? == ValueType::Void {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        format!("'{name}' não pode receber uma expressão vazia"),
                        argument.line,
                        argument.column,
                    )]);
                }
            }
            return Ok(ValueType::Void);
        }
        if name == "limpa" {
            self.check_arity(name, arguments, 0, expression)?;
            return Ok(ValueType::Void);
        }
        if name == "leia" {
            if arguments.is_empty() {
                return Err(vec![self.error_at(
                    DiagnosticKind::Type,
                    "'leia' precisa receber ao menos uma variável",
                    expression.line,
                    expression.column,
                )]);
            }
            for argument in arguments {
                let (target_type, constant) = self.target(argument)?;
                if matches!(target_type, ValueType::Array(..)) {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "'leia' precisa receber uma variável simples",
                        argument.line,
                        argument.column,
                    )]);
                }
                if constant {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "não é possível ler para uma constante",
                        argument.line,
                        argument.column,
                    )]);
                }
                self.mark_target_initialized(argument);
            }
            return Ok(ValueType::Void);
        }

        if name == "sorteia" {
            self.check_arity(name, arguments, 2, expression)?;
            for argument in arguments {
                let actual = self.expression(argument)?;
                self.expect_scalar(actual, Type::Integer, argument)?;
            }
            return Ok(ValueType::Scalar(Type::Integer));
        }

        if let Some((module, function)) = name.rsplit_once('.') {
            let Some(library) = self.libraries.get(module).cloned() else {
                return Err(vec![self.error_at(
                    DiagnosticKind::Type,
                    format!("biblioteca '{module}' não incluída"),
                    expression.line,
                    expression.column,
                )]);
            };
            let Some((arity, result)) = builtin_signature(&library, function) else {
                return Err(vec![self.error_at(
                    DiagnosticKind::Type,
                    format!("função '{function}' não encontrada na biblioteca '{library}'"),
                    expression.line,
                    expression.column,
                )]);
            };
            if let Some(arity) = arity {
                self.check_arity(
                    &format!("{library}.{function}"),
                    arguments,
                    arity,
                    expression,
                )?;
            }
            let types = builtin_argument_types(&library, function);
            for (index, argument) in arguments.iter().enumerate() {
                if let Some(expected) = types.and_then(|types| types.get(index)) {
                    if matches!(expected, BuiltinArgument::ArrayReference(_, _)) {
                        let (actual, constant) = self.target(argument)?;
                        if constant {
                            return Err(vec![self.error_at(
                                DiagnosticKind::Type,
                                "não é possível passar uma constante por referência",
                                argument.line,
                                argument.column,
                            )]);
                        }
                        self.expect_builtin_argument(*expected, actual, argument)?;
                        self.mark_target_initialized(argument);
                    } else {
                        let actual = self.expression(argument)?;
                        self.expect_builtin_argument(*expected, actual, argument)?;
                    }
                } else {
                    self.expression(argument)?;
                }
            }
            return Ok(result);
        }

        let Some(candidates) = self.functions.get(name).cloned() else {
            return Err(vec![self.error_at(
                DiagnosticKind::Type,
                format!("função '{name}' não encontrada"),
                expression.line,
                expression.column,
            )]);
        };
        let candidates: Vec<_> = candidates
            .into_iter()
            .filter(|function| function.parameters.len() == arguments.len())
            .collect();
        if candidates.is_empty() {
            let arities = self.functions[name]
                .iter()
                .map(|function| function.parameters.len().to_string())
                .collect::<Vec<_>>()
                .join(" ou ");
            return Err(vec![self.error_at(
                DiagnosticKind::Type,
                format!("a função '{name}' espera {arities} argumento(s)"),
                expression.line,
                expression.column,
            )]);
        }

        let mut arguments_types = Vec::with_capacity(arguments.len());
        for (index, argument) in arguments.iter().enumerate() {
            if candidates
                .iter()
                .all(|function| function.parameters[index].by_reference)
            {
                let (ty, constant) = self.target(argument)?;
                if constant {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "não é possível passar uma constante por referência",
                        argument.line,
                        argument.column,
                    )]);
                }
                arguments_types.push(ty);
            } else {
                arguments_types.push(self.expression(argument)?);
            }
        }

        let mut matching: Vec<_> = candidates
            .into_iter()
            .filter_map(|function| {
                let mut score = 0_u32;
                for (parameter, actual) in function.parameters.iter().zip(&arguments_types) {
                    let expected = if parameter.dimensions == 0 {
                        ValueType::Scalar(parameter.ty)
                    } else {
                        ValueType::Array(parameter.ty, parameter.dimensions)
                    };
                    if parameter.by_reference && *actual == expected {
                        continue;
                    }
                    if !parameter.by_reference && *actual == expected {
                        continue;
                    }
                    if !parameter.by_reference
                        && *actual == ValueType::Scalar(Type::Integer)
                        && parameter.ty == Type::Real
                        && parameter.dimensions == 0
                    {
                        score += 1;
                        continue;
                    }
                    return None;
                }
                Some((score, function))
            })
            .collect();
        matching.sort_by_key(|(score, _)| *score);
        let best_score = matching.first().map(|(score, _)| *score);
        let best_count = best_score.map_or(0, |score| {
            matching
                .iter()
                .take_while(|(candidate_score, _)| *candidate_score == score)
                .count()
        });
        if best_count != 1 {
            return Err(vec![self.error_at(
                DiagnosticKind::Type,
                if best_count == 0 {
                    format!("nenhuma assinatura da função '{name}' aceita estes argumentos")
                } else {
                    format!("chamada ambígua para a função '{name}'")
                },
                expression.line,
                expression.column,
            )]);
        }
        let function = matching[0].1;
        for (parameter, argument) in function.parameters.iter().zip(arguments) {
            if parameter.by_reference && writes_on_all_returns(&function.body, &parameter.name) {
                self.mark_target_initialized(argument);
            }
        }
        Ok(function
            .return_type
            .map(ValueType::Scalar)
            .unwrap_or(ValueType::Void))
    }
}

// A reference can initialize its caller only when every returning path writes it.
fn writes_on_all_returns(statement: &Statement, name: &str) -> bool {
    match &statement.kind {
        StatementKind::Expression(expression) => match &expression.kind {
            ExpressionKind::Assign { target, operator: AssignmentOperator::Assign, .. } =>
                matches!(&target.kind, ExpressionKind::Variable(target_name) if target_name == name),
            ExpressionKind::Call { callee, arguments } if matches!(&callee.kind, ExpressionKind::Variable(function) if function == "leia") =>
                arguments.iter().any(|arg| matches!(&arg.kind, ExpressionKind::Variable(target_name) if target_name == name)),
            _ => false,
        },
        StatementKind::Block(statements) => {
            for statement in statements {
                if writes_on_all_returns(statement, name) { return true; }
                if may_return(statement) { return false; }
            }
            false
        }
        StatementKind::If { then_branch, else_branch: Some(else_branch), .. } =>
            writes_on_all_returns(then_branch, name) && writes_on_all_returns(else_branch, name),
        _ => false,
    }
}

fn may_return(statement: &Statement) -> bool {
    match &statement.kind {
        StatementKind::Return(_) => true,
        StatementKind::Block(statements) => statements.iter().any(may_return),
        StatementKind::If {
            then_branch,
            else_branch,
            ..
        } => may_return(then_branch) || else_branch.as_deref().is_some_and(may_return),
        StatementKind::While { body, .. }
        | StatementKind::DoWhile { body, .. }
        | StatementKind::For { body, .. } => may_return(body),
        StatementKind::Switch { cases, .. } => {
            cases.iter().any(|case| case.body.iter().any(may_return))
        }
        _ => false,
    }
}
