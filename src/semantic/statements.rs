use super::*;

impl<'a> Analyzer<'a> {
    pub(super) fn statement(&mut self, statement: &Statement) -> Result<Flow, Vec<Diagnostic>> {
        match &statement.kind {
            StatementKind::Block(statements) => {
                self.scopes.push(HashMap::new());
                let mut result = self.sequence(statements);
                self.scopes.pop();
                if let Ok(flow) = &mut result {
                    for path in &mut flow.breaks {
                        path.pop();
                    }
                }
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
                Ok(Flow::normal())
            }
            StatementKind::Expression(expression) => {
                self.expression(expression)?;
                Ok(Flow::normal())
            }
            StatementKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition_type = self.expression(condition)?;
                self.expect_scalar(condition_type, Type::Logical, condition)?;
                let before = self.scopes.clone();
                let then_flow = self.statement(then_branch)?;
                let then_scopes = self.scopes.clone();
                self.scopes = before.clone();
                let else_flow = if let Some(else_branch) = else_branch {
                    self.statement(else_branch)?
                } else {
                    Flow::normal()
                };
                let else_scopes = self.scopes.clone();
                let mut continuing = Vec::new();
                if then_flow.normal {
                    continuing.push(then_scopes);
                }
                if else_flow.normal {
                    continuing.push(else_scopes);
                }
                self.scopes = merge_scopes(&before, &continuing);
                let mut breaks = then_flow.breaks;
                breaks.extend(else_flow.breaks);
                Ok(Flow {
                    normal: !continuing.is_empty(),
                    breaks,
                })
            }
            StatementKind::While { condition, body } => {
                let condition_type = self.expression(condition)?;
                self.expect_scalar(condition_type, Type::Logical, condition)?;
                let before = self.scopes.clone();
                self.loop_depth += 1;
                self.statement(body)?;
                self.loop_depth -= 1;
                self.scopes = before;
                Ok(Flow::normal())
            }
            StatementKind::DoWhile { body, condition } => {
                let before = self.scopes.clone();
                self.loop_depth += 1;
                let flow = self.statement(body)?;
                self.loop_depth -= 1;
                let mut exits = flow.breaks;
                if flow.normal {
                    let condition_type = self.expression(condition)?;
                    self.expect_scalar(condition_type, Type::Logical, condition)?;
                    exits.push(self.scopes.clone());
                }
                self.scopes = merge_scopes(&before, &exits);
                Ok(Flow {
                    normal: !exits.is_empty(),
                    breaks: Vec::new(),
                })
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
                let before = self.scopes.clone();
                self.loop_depth += 1;
                self.statement(body)?;
                self.loop_depth -= 1;
                if let Some(increment) = increment {
                    self.expression(increment)?;
                }
                self.scopes = before;
                self.scopes.pop();
                Ok(Flow::normal())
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
                let before = self.scopes.clone();
                self.switch_depth += 1;
                let mut exits = Vec::new();
                let mut fallthrough = None;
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
                    let mut incoming = vec![before.clone()];
                    if let Some(path) = fallthrough.take() {
                        incoming.push(path);
                    }
                    self.scopes = merge_scopes(&before, &incoming);
                    let flow = self.sequence(&case.body)?;
                    exits.extend(flow.breaks);
                    if flow.normal {
                        fallthrough = Some(self.scopes.clone());
                    }
                }
                self.switch_depth -= 1;
                if let Some(path) = fallthrough {
                    exits.push(path);
                }
                if !cases.iter().any(|case| case.value.is_none()) {
                    exits.push(before.clone());
                }
                self.scopes = merge_scopes(&before, &exits);
                Ok(Flow {
                    normal: !exits.is_empty(),
                    breaks: Vec::new(),
                })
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
                Ok(Flow::stopped())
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
                Ok(Flow {
                    normal: false,
                    breaks: vec![self.scopes.clone()],
                })
            }
        }
    }

    pub(super) fn sequence(&mut self, statements: &[Statement]) -> Result<Flow, Vec<Diagnostic>> {
        let mut flow = Flow::normal();
        for statement in statements {
            if flow.normal {
                let next = self.statement(statement)?;
                flow.normal = next.normal;
                flow.breaks.extend(next.breaks);
            } else {
                let before = self.scopes.clone();
                self.statement(statement)?;
                self.scopes = before;
            }
        }
        Ok(flow)
    }
}
