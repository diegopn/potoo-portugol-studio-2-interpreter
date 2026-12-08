use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn declare_variable(
        &mut self,
        variable: &Variable,
        statement: &Statement,
    ) -> Result<(), Diagnostic> {
        if variable.is_constant && variable.initializer.is_none() {
            return Err(runtime_error(
                statement,
                format!(
                    "a constante '{}' precisa de um valor inicial",
                    variable.name
                ),
            ));
        }
        if self
            .scopes
            .last()
            .is_some_and(|scope| scope.contains_key(&variable.name))
        {
            return Err(runtime_error(
                statement,
                format!(
                    "a variável '{}' já foi declarada neste escopo",
                    variable.name
                ),
            ));
        }
        let value = if variable.dimensions.is_empty() {
            let value = Value::default_for(variable.ty);
            match &variable.initializer {
                Some(expression) => self
                    .evaluate(expression)?
                    .coerce_to(variable.ty, expression)?,
                None => value,
            }
        } else {
            if variable.dimensions.len() > MAX_ARRAY_DIMENSIONS {
                return Err(runtime_error(
                    statement,
                    format!("vetores podem ter no máximo {MAX_ARRAY_DIMENSIONS} dimensões"),
                ));
            }
            let declared_dimensions = self.evaluate_array_dimensions(&variable.dimensions)?;
            let dimensions = match &variable.initializer {
                Some(initializer) => {
                    self.resolve_array_dimensions(&declared_dimensions, initializer)?
                }
                None if declared_dimensions.contains(&0)
                    && variable.dimensions.iter().any(Option::is_none) =>
                {
                    return Err(runtime_error(
                        statement,
                        "o tamanho do vetor precisa ser informado ou inferido por valores iniciais",
                    ));
                }
                None => declared_dimensions,
            };
            let mut elements_at_level = 1_usize;
            let mut element_count = 0_usize;
            for dimension in &dimensions {
                elements_at_level = elements_at_level
                    .checked_mul(*dimension)
                    .ok_or_else(|| runtime_error(statement, "tamanho do vetor fora do limite"))?;
                element_count = element_count
                    .checked_add(elements_at_level)
                    .ok_or_else(|| runtime_error(statement, "tamanho do vetor fora do limite"))?;
            }
            let total_elements = self
                .array_elements_allocated
                .checked_add(element_count)
                .ok_or_else(|| runtime_error(statement, "limite de elementos excedido"))?;
            if total_elements > self.array_element_limit {
                return Err(runtime_error(
                    statement,
                    format!(
                        "programa excede o limite de elementos de vetores ({})",
                        self.array_element_limit
                    ),
                ));
            }
            self.array_elements_allocated = total_elements;
            match &variable.initializer {
                Some(initializer) => {
                    self.initialize_array(variable.ty, &dimensions, initializer)?
                }
                None => make_array(variable.ty, &dimensions),
            }
        };
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(
                variable.name.clone(),
                Binding {
                    ty: variable.ty,
                    dimensions: variable.dimensions.len(),
                    is_constant: variable.is_constant,
                    value: Rc::new(RefCell::new(value)),
                },
            );
        }
        Ok(())
    }

    pub(in crate::interpreter) fn evaluate_array_dimensions(
        &mut self,
        declared: &[Option<Expression>],
    ) -> Result<Vec<usize>, Diagnostic> {
        declared
            .iter()
            .map(|dimension| {
                let Some(expression) = dimension else {
                    return Ok(0);
                };
                let size = self.evaluate(expression)?.as_integer(expression)?;
                usize::try_from(size)
                    .map_err(|_| runtime_error(expression, "tamanho de vetor negativo"))
            })
            .collect()
    }

    pub(in crate::interpreter) fn resolve_array_dimensions(
        &self,
        declared: &[usize],
        initializer: &Expression,
    ) -> Result<Vec<usize>, Diagnostic> {
        let mut dimensions = declared.to_vec();
        let mut current = Some(initializer);
        let dimension_count = dimensions.len();
        for (index, dimension) in dimensions.iter_mut().enumerate() {
            if let Some(expression) = current {
                let ExpressionKind::ArrayLiteral(items) = &expression.kind else {
                    return Err(runtime_error(
                        expression,
                        "esperada uma lista de valores entre chaves para iniciar o vetor",
                    ));
                };
                if *dimension == 0 {
                    *dimension = items.len();
                }
                if items.len() != *dimension {
                    return Err(runtime_error(
                        expression,
                        format!(
                            "o vetor foi declarado com {} valor(es), mas recebeu {}",
                            *dimension,
                            items.len()
                        ),
                    ));
                }
                current = items.first();
            }
            if index + 1 == dimension_count {
                break;
            }
        }
        Ok(dimensions)
    }

    pub(in crate::interpreter) fn initialize_array(
        &mut self,
        ty: Type,
        dimensions: &[usize],
        initializer: &Expression,
    ) -> Result<Value, Diagnostic> {
        let ExpressionKind::ArrayLiteral(items) = &initializer.kind else {
            return Err(runtime_error(
                initializer,
                "esperada uma lista de valores entre chaves para iniciar o vetor",
            ));
        };
        let length = dimensions[0];
        if items.len() != length {
            return Err(runtime_error(
                initializer,
                format!(
                    "o vetor foi declarado com {length} valor(es), mas recebeu {}",
                    items.len()
                ),
            ));
        }

        let mut values = Vec::with_capacity(length);
        for index in 0..length {
            let value = if let Some(item) = items.get(index) {
                if dimensions.len() == 1 {
                    self.evaluate(item)?.coerce_to(ty, item)?
                } else {
                    self.initialize_array(ty, &dimensions[1..], item)?
                }
            } else if dimensions.len() == 1 {
                Value::default_for(ty)
            } else {
                make_array(ty, &dimensions[1..])
            };
            values.push(Rc::new(RefCell::new(value)));
        }
        Ok(Value::Array(Rc::new(RefCell::new(values))))
    }
}
