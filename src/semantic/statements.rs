use super::*;

impl<'a> Analyzer<'a> {
    pub(super) fn statement(&mut self, statement: &Statement) -> Result<bool, Vec<Diagnostic>> {
        match &statement.kind {
            StatementKind::Block(statements) => {
                self.scopes.push(HashMap::new());
                let result = self.sequence(statements);
                self.scopes.pop();
                result
            }
            StatementKind::Variables(variables) => {
                for variable in variables {
                    if variable.ty == Type::Void {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            "variável não pode ter tipo vazio",
                            statement.line,
                            statement.column,
                        )]);
                    }
                    if self
                        .scopes
                        .last()
                        .expect("active scope")
                        .contains_key(&variable.name)
                    {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            format!("variável '{}' declarada mais de uma vez", variable.name),
                            statement.line,
                            statement.column,
                        )]);
                    }
                    if is_reserved_function(&variable.name) {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            format!("o nome '{}' é reservado para a linguagem", variable.name),
                            statement.line,
                            statement.column,
                        )]);
                    }
                    if self.scopes.len() == 1 && self.functions.contains_key(variable.name.as_str())
                    {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            format!("'{}' já foi declarado como função", variable.name),
                            statement.line,
                            statement.column,
                        )]);
                    }
                    if variable.dimensions.len() > 2 {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            "vetores podem ter no máximo duas dimensões",
                            statement.line,
                            statement.column,
                        )]);
                    }
                    let mut declared_sizes = Vec::with_capacity(variable.dimensions.len());
                    for dimension in &variable.dimensions {
                        let Some(dimension) = dimension else {
                            if variable.initializer.is_none() {
                                return Err(vec![self.error_at(
                                    DiagnosticKind::Type,
                                    "uma dimensão de vetor local precisa de tamanho",
                                    statement.line,
                                    statement.column,
                                )]);
                            }
                            declared_sizes.push(None);
                            continue;
                        };
                        let size_type = self.expression(dimension)?;
                        self.expect_scalar(size_type, Type::Integer, dimension)?;
                        let Some(size) = self.constant_integer(dimension) else {
                            return Err(vec![self.error_at(
                                DiagnosticKind::Type,
                                "o tamanho de vetor deve ser uma constante inteira",
                                dimension.line,
                                dimension.column,
                            )]);
                        };
                        if size <= 0 {
                            return Err(vec![self.error_at(
                                DiagnosticKind::Type,
                                "o tamanho de vetor deve ser positivo",
                                dimension.line,
                                dimension.column,
                            )]);
                        }
                        declared_sizes.push(usize::try_from(size).ok());
                    }
                    if variable.is_constant && variable.initializer.is_none() {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            format!(
                                "a constante '{}' precisa de um valor inicial",
                                variable.name
                            ),
                            statement.line,
                            statement.column,
                        )]);
                    }
                    if variable.is_constant
                        && variable.dimensions.is_empty()
                        && variable
                            .initializer
                            .as_ref()
                            .is_some_and(|initializer| !is_constant_literal(initializer))
                    {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            format!(
                                "a constante '{}' deve ser inicializada com um literal",
                                variable.name
                            ),
                            statement.line,
                            statement.column,
                        )]);
                    }
                    let constant_integer = variable
                        .is_constant
                        .then(|| {
                            variable
                                .initializer
                                .as_ref()
                                .and_then(constant_literal_integer)
                        })
                        .flatten();
                    self.scopes.last_mut().expect("active scope").insert(
                        variable.name.clone(),
                        VariableInfo {
                            ty: variable.ty,
                            dimensions: variable.dimensions.len(),
                            is_constant: variable.is_constant,
                            constant_integer,
                            initialized: !variable.dimensions.is_empty(),
                        },
                    );
                    if let Some(initializer) = &variable.initializer {
                        let actual = self.expression(initializer)?;
                        self.expect_variable_type(
                            variable.ty,
                            variable.dimensions.len(),
                            actual,
                            initializer,
                        )?;
                        if !variable.dimensions.is_empty()
                            && !array_initializer_matches_dimensions(initializer, &declared_sizes)
                        {
                            return Err(vec![self.error_at(
                                DiagnosticKind::Type,
                                "a quantidade de valores não corresponde ao tamanho do vetor",
                                initializer.line,
                                initializer.column,
                            )]);
                        }
                        self.mark_initialized(&variable.name);
                    }
                }
                Ok(false)
            }
            StatementKind::Expression(expression) => {
                self.expression(expression)?;
                Ok(false)
            }
            StatementKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition_type = self.expression(condition)?;
                self.expect_scalar(condition_type, Type::Logical, condition)?;
                let before = self.scopes.clone();
                let then_returns = self.statement(then_branch)?;
                let then_scopes = self.scopes.clone();
                self.scopes = before.clone();
                let (else_returns, else_scopes) = if let Some(else_branch) = else_branch {
                    let returns = self.statement(else_branch)?;
                    (returns, self.scopes.clone())
                } else {
                    (false, before.clone())
                };
                let mut continuing_paths = Vec::with_capacity(2);
                if !then_returns {
                    continuing_paths.push(&then_scopes);
                }
                if !else_returns {
                    continuing_paths.push(&else_scopes);
                }
                let mut merged_scopes = before;
                for (scope_index, scope) in merged_scopes.iter_mut().enumerate() {
                    for (name, variable) in scope {
                        if !continuing_paths.is_empty() {
                            variable.initialized = continuing_paths.iter().all(|path| {
                                path.get(scope_index)
                                    .and_then(|scope| scope.get(name))
                                    .is_some_and(|branch_variable| branch_variable.initialized)
                            });
                        }
                    }
                }
                self.scopes = merged_scopes;
                Ok(else_branch.is_some() && then_returns && else_returns)
            }
            StatementKind::While { condition, body } => {
                let condition_type = self.expression(condition)?;
                self.expect_scalar(condition_type, Type::Logical, condition)?;
                let before = self.scopes.clone();
                self.loop_depth += 1;
                self.statement(body)?;
                self.loop_depth -= 1;
                self.scopes = before;
                Ok(false)
            }
            StatementKind::DoWhile { body, condition } => {
                self.loop_depth += 1;
                self.statement(body)?;
                self.loop_depth -= 1;
                let condition_type = self.expression(condition)?;
                self.expect_scalar(condition_type, Type::Logical, condition)?;
                Ok(false)
            }
            StatementKind::For {
                initializer,
                condition,
                increment,
                body,
            } => {
                self.scopes.push(HashMap::new());
                if let Some(initializer) = initializer {
                    self.statement(initializer)?;
                }
                if let Some(condition) = condition {
                    let condition_type = self.expression(condition)?;
                    self.expect_scalar(condition_type, Type::Logical, condition)?;
                }
                if let Some(increment) = increment {
                    self.expression(increment)?;
                }
                let before = self.scopes.clone();
                self.loop_depth += 1;
                self.statement(body)?;
                self.loop_depth -= 1;
                self.scopes = before;
                self.scopes.pop();
                Ok(false)
            }
            StatementKind::Switch { expression, cases } => {
                let switch_type = self.expression(expression)?;
                if !matches!(
                    switch_type,
                    ValueType::Scalar(Type::Integer | Type::Character)
                ) {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "a expressão de 'escolha' precisa ser inteira ou caractere",
                        expression.line,
                        expression.column,
                    )]);
                }
                self.switch_depth += 1;
                let mut case_returns = true;
                for case in cases {
                    if let Some(value) = &case.value {
                        let case_type = self.expression(value)?;
                        if switch_type != case_type {
                            return Err(vec![self.error_at(
                                DiagnosticKind::Type,
                                "o valor de 'caso' deve ter o mesmo tipo da expressão de 'escolha'",
                                value.line,
                                value.column,
                            )]);
                        }
                    }
                    case_returns &= self.sequence_until_break(&case.body)?;
                }
                self.switch_depth -= 1;
                Ok(cases.last().is_some_and(|case| case.value.is_none()) && case_returns)
            }
            StatementKind::Return(value) => {
                if !self.in_function {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "'retorne' não pode aparecer fora de uma função",
                        statement.line,
                        statement.column,
                    )]);
                }
                match (self.return_type, value) {
                    (Some(expected), Some(value)) => {
                        let actual = self.expression(value)?;
                        self.expect_scalar(actual, expected, value)?;
                    }
                    (Some(_), None) => {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            "a função precisa retornar um valor",
                            statement.line,
                            statement.column,
                        )]);
                    }
                    (None, Some(value)) => {
                        self.expression(value)?;
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            "uma função vazia não pode retornar um valor",
                            statement.line,
                            statement.column,
                        )]);
                    }
                    (None, None) => {}
                }
                Ok(true)
            }
            StatementKind::Break => {
                if self.loop_depth == 0 && self.switch_depth == 0 {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        "'pare' não pode aparecer fora de um laço ou 'escolha'",
                        statement.line,
                        statement.column,
                    )]);
                }
                Ok(false)
            }
        }
    }

    pub(super) fn sequence(&mut self, statements: &[Statement]) -> Result<bool, Vec<Diagnostic>> {
        let mut always_returns = false;
        for statement in statements {
            if always_returns {
                let before = self.scopes.clone();
                self.statement(statement)?;
                self.scopes = before;
            } else {
                always_returns = self.statement(statement)?;
            }
        }
        Ok(always_returns)
    }

    pub(super) fn sequence_until_break(
        &mut self,
        statements: &[Statement],
    ) -> Result<bool, Vec<Diagnostic>> {
        let mut always_returns = false;
        let mut stopped = false;
        for statement in statements {
            if stopped {
                let before = self.scopes.clone();
                self.statement(statement)?;
                self.scopes = before;
            } else if matches!(&statement.kind, StatementKind::Break) {
                self.statement(statement)?;
                stopped = true;
            } else {
                always_returns = self.statement(statement)?;
                stopped = always_returns;
            }
        }
        Ok(always_returns)
    }
}
