use super::*;

impl<'a> Interpreter<'a> {
    pub fn new(program: Program, io: &'a mut dyn RuntimeIo, options: ExecutionOptions) -> Self {
        let mut functions: HashMap<String, Vec<Rc<Function>>> = HashMap::new();
        for function in program.functions {
            functions
                .entry(function.name.clone())
                .or_default()
                .push(Rc::new(function));
        }
        let random_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let random_state = (random_seed ^ 0x5DEECE66D) & ((1_u64 << 48) - 1);
        Self {
            libraries: program.libraries,
            functions,
            global_statements: program.statements,
            scopes: vec![HashMap::new()],
            function_scope_indices: Vec::new(),
            io,
            steps: 0,
            step_limit: options.max_steps,
            output_bytes: 0,
            output_limit: options.max_output_bytes,
            string_limit: options.max_string_bytes,
            wait_limit_millis: options.max_wait_millis,
            wait_millis_used: 0,
            array_elements_allocated: 0,
            array_element_limit: options.max_array_elements,
            call_depth: 0,
            util_start_time: std::time::Instant::now(),
            random_state: random_state.max(1),
            objects: ObjectStore::new(options.max_array_elements),
            internet_timeout_millis: 2_000,
            custom_http_request: None,
            step_next: false,
            stopped: false,
        }
    }

    pub fn execute(mut self) -> Result<(), Vec<Diagnostic>> {
        let result = self.run();
        // Cancellation is a successful early exit, including inside expressions.
        if self.stopped {
            return Ok(());
        }
        result.map(|_| ()).map_err(|diagnostic| vec![diagnostic])
    }

    pub(in crate::interpreter) fn run(&mut self) -> Result<Value, Diagnostic> {
        let statements = std::mem::take(&mut self.global_statements);
        let flow = self.execute_statements(&statements);
        self.global_statements = statements;
        match flow? {
            Flow::Normal => {}
            Flow::Return(_) => {
                return Err(Diagnostic::new(
                    DiagnosticKind::Runtime,
                    "'retorne' não pode aparecer fora de uma função",
                    1,
                    1,
                ));
            }
            Flow::Break => {
                return Err(Diagnostic::new(
                    DiagnosticKind::Runtime,
                    "'pare' não pode aparecer fora de um laço ou 'escolha'",
                    1,
                    1,
                ));
            }
            Flow::Stop => return Ok(Value::Null),
        }
        if !self.functions.contains_key(crate::ENTRY_POINT) {
            return Err(Diagnostic::new(
                DiagnosticKind::Runtime,
                "função 'inicio' não encontrada",
                1,
                1,
            ));
        }
        self.call_function(crate::ENTRY_POINT, &[], 1, 1)
    }

    pub(in crate::interpreter) fn execute_statement(
        &mut self,
        statement: &Statement,
    ) -> Result<Flow, Diagnostic> {
        if self.stopped {
            return Ok(Flow::Stop);
        }
        self.tick(statement.line, statement.column)?;
        if self.stopped {
            return Ok(Flow::Stop);
        }
        if self.before_statement(statement)? {
            return Ok(Flow::Stop);
        }
        match &statement.kind {
            StatementKind::Block(statements) => {
                self.scopes.push(HashMap::new());
                let result = self.execute_statements(statements);
                self.scopes.pop();
                result
            }
            StatementKind::Variables(variables) => {
                for variable in variables {
                    self.declare_variable(variable, statement)?;
                }
                Ok(Flow::Normal)
            }
            StatementKind::Expression(expression) => {
                self.evaluate(expression)?;
                if self.stopped {
                    Ok(Flow::Stop)
                } else {
                    Ok(Flow::Normal)
                }
            }
            StatementKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                if self.evaluate(condition)?.as_logical(condition)? {
                    self.execute_statement(then_branch)
                } else if let Some(else_branch) = else_branch {
                    self.execute_statement(else_branch)
                } else {
                    Ok(Flow::Normal)
                }
            }
            StatementKind::While { condition, body } => {
                while self.evaluate(condition)?.as_logical(condition)? {
                    match self.execute_statement(body)? {
                        Flow::Normal => {}
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                        Flow::Break => break,
                        Flow::Stop => return Ok(Flow::Stop),
                    }
                    self.tick(statement.line, statement.column)?;
                    if self.stopped {
                        return Ok(Flow::Stop);
                    }
                }
                Ok(Flow::Normal)
            }
            StatementKind::DoWhile { body, condition } => {
                loop {
                    match self.execute_statement(body)? {
                        Flow::Normal => {}
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                        Flow::Break => break,
                        Flow::Stop => return Ok(Flow::Stop),
                    }
                    self.tick(statement.line, statement.column)?;
                    if self.stopped {
                        return Ok(Flow::Stop);
                    }
                    if !self.evaluate(condition)?.as_logical(condition)? {
                        break;
                    }
                }
                Ok(Flow::Normal)
            }
            StatementKind::For {
                initializer,
                condition,
                increment,
                body,
            } => {
                self.scopes.push(HashMap::new());
                let loop_result = (|| {
                    if let Some(initializer) = initializer {
                        match self.execute_statement(initializer)? {
                            Flow::Return(value) => return Ok(Flow::Return(value)),
                            Flow::Stop => return Ok(Flow::Stop),
                            Flow::Break => return Ok(Flow::Break),
                            Flow::Normal => {}
                        }
                    }
                    loop {
                        if let Some(condition) = condition
                            && !self.evaluate(condition)?.as_logical(condition)?
                        {
                            break;
                        }
                        match self.execute_statement(body)? {
                            Flow::Normal => {}
                            Flow::Return(value) => return Ok(Flow::Return(value)),
                            Flow::Break => break,
                            Flow::Stop => return Ok(Flow::Stop),
                        }
                        if let Some(increment) = increment {
                            self.evaluate(increment)?;
                        }
                        self.tick(statement.line, statement.column)?;
                        if self.stopped {
                            return Ok(Flow::Stop);
                        }
                    }
                    Ok(Flow::Normal)
                })();
                self.scopes.pop();
                loop_result
            }
            StatementKind::Switch { expression, cases } => {
                let value = self.evaluate(expression)?;
                let mut matching_case = None;
                for (index, case) in cases.iter().enumerate() {
                    if let Some(case_value) = &case.value {
                        let candidate = self.evaluate(case_value)?;
                        if values_equal(&value, &candidate) {
                            matching_case = Some(index);
                            break;
                        }
                    }
                }
                let start =
                    matching_case.or_else(|| cases.iter().position(|case| case.value.is_none()));
                if let Some(start) = start {
                    for case in &cases[start..] {
                        match self.execute_statements(&case.body)? {
                            Flow::Normal => {}
                            Flow::Break => return Ok(Flow::Normal),
                            Flow::Stop => return Ok(Flow::Stop),
                            flow @ Flow::Return(_) => return Ok(flow),
                        }
                    }
                }
                Ok(Flow::Normal)
            }
            StatementKind::Return(value) => {
                let value = match value {
                    Some(expression) => self.evaluate(expression)?,
                    None => Value::Null,
                };
                if self.stopped {
                    Ok(Flow::Stop)
                } else {
                    Ok(Flow::Return(value))
                }
            }
            StatementKind::Break => Ok(Flow::Break),
        }
    }

    pub(in crate::interpreter) fn before_statement(
        &mut self,
        statement: &Statement,
    ) -> Result<bool, Diagnostic> {
        if !self.io.is_debugging() && !self.step_next {
            return Ok(false);
        }
        let point = ExecutionPoint {
            location: SourceLocation {
                line: statement.line,
                column: statement.column,
            },
            variables: self.visible_variables(),
        };
        let action = self.io.on_statement(&point).map_err(|message| {
            Diagnostic::new(
                DiagnosticKind::Runtime,
                format!("falha no controle de execução: {message}"),
                statement.line,
                statement.column,
            )
        })?;
        match action {
            ControlAction::Continue => self.step_next = false,
            ControlAction::Step => self.step_next = true,
            ControlAction::Stop => {
                self.stopped = true;
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(in crate::interpreter) fn visible_variables(&self) -> Vec<VariableSnapshot> {
        let mut visible = std::collections::BTreeMap::new();
        let function_scope = self.function_scope_indices.last().copied().unwrap_or(0);
        for (index, scope) in self.scopes.iter().enumerate() {
            if index != 0 && index < function_scope {
                continue;
            }
            for (name, binding) in scope {
                visible.insert(name.clone(), binding.value.borrow().to_text());
            }
        }
        visible
            .into_iter()
            .map(|(name, value)| VariableSnapshot { name, value })
            .collect()
    }

    pub(in crate::interpreter) fn execute_statements(
        &mut self,
        statements: &[Statement],
    ) -> Result<Flow, Diagnostic> {
        for statement in statements {
            match self.execute_statement(statement)? {
                Flow::Normal => {}
                flow => return Ok(flow),
            }
        }
        Ok(Flow::Normal)
    }
}
