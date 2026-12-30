use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn read_into(
        &mut self,
        arguments: &[Expression],
        call: &Expression,
    ) -> Result<(), Diagnostic> {
        if arguments.is_empty() {
            return Err(runtime_error(
                call,
                "'leia' precisa receber ao menos uma variável",
            ));
        }
        let mut targets = Vec::with_capacity(arguments.len());
        for source_target in arguments {
            let target = self.prepare_target(source_target)?;
            if target.is_constant {
                return Err(runtime_error(
                    source_target,
                    "não é possível alterar uma constante com 'leia'",
                ));
            }
            if target.dimensions > 0 {
                return Err(runtime_error(
                    source_target,
                    "'leia' precisa receber uma variável simples",
                ));
            }
            targets.push(target);
        }
        for (source_target, target) in arguments.iter().zip(targets) {
            let ty = target.ty;
            let units = self.io.read_line_utf16().map_err(|message| {
                runtime_error(
                    source_target,
                    format!("não foi possível ler a entrada: {message}"),
                )
            })?;
            let value = match ty {
                Type::String => Value::from_units(units),
                Type::Character if units.len() == 1 => Value::from_unit(units[0]),
                _ => {
                    let text = String::from_utf16(&units).map_err(|_| {
                        runtime_error(source_target, "entrada contém unidades UTF-16 isoladas")
                    })?;
                    parse_input(&text, ty, source_target)?
                }
            };
            self.store_target(&target, value, source_target)?;
        }
        Ok(())
    }

    pub(in crate::interpreter) fn prepare_target(
        &mut self,
        target: &Expression,
    ) -> Result<PreparedTarget, Diagnostic> {
        match &target.kind {
            ExpressionKind::Variable(name) => self
                .lookup(name)
                .map(|binding| PreparedTarget {
                    value: binding.value.clone(),
                    ty: binding.ty,
                    dimensions: binding.dimensions,
                    is_constant: binding.is_constant,
                })
                .ok_or_else(|| runtime_error(target, format!("variável '{name}' não declarada"))),
            ExpressionKind::Index { target, index } => {
                let parent = self.prepare_target(target)?;
                let array = parent.value.borrow().clone();
                let Value::Array(values) = array else {
                    return Err(runtime_error(target, "o valor não é um vetor"));
                };
                let index = self.evaluate(index)?.as_integer(target)?;
                let index = usize::try_from(index)
                    .map_err(|_| runtime_error(target, "índice de vetor negativo"))?;
                values
                    .borrow()
                    .get(index)
                    .map(|value| PreparedTarget {
                        value: value.clone(),
                        ty: parent.ty,
                        dimensions: parent.dimensions.saturating_sub(1),
                        is_constant: parent.is_constant,
                    })
                    .ok_or_else(|| runtime_error(target, "índice de vetor fora do limite"))
            }
            _ => Err(runtime_error(
                target,
                "esperado uma variável para atribuição",
            )),
        }
    }

    pub(in crate::interpreter) fn target_type(
        &self,
        target: &Expression,
    ) -> Result<Type, Diagnostic> {
        match &target.kind {
            ExpressionKind::Variable(name) => self
                .lookup(name)
                .map(|binding| binding.ty)
                .ok_or_else(|| runtime_error(target, format!("variável '{name}' não declarada"))),
            ExpressionKind::Index { target, .. } => self.target_type(target),
            _ => Err(runtime_error(
                target,
                "esperado uma variável para atribuição",
            )),
        }
    }

    pub(in crate::interpreter) fn store_target(
        &self,
        target: &PreparedTarget,
        value: Value,
        context: &Expression,
    ) -> Result<(), Diagnostic> {
        if target.is_constant {
            return Err(runtime_error(
                context,
                "não é possível alterar uma constante",
            ));
        }
        if target.dimensions > 0 {
            return Err(runtime_error(
                context,
                "não é possível substituir um vetor inteiro",
            ));
        }
        let value = value.coerce_to(target.ty, context)?;
        self.validate_string_size(&value, context)?;
        *target.value.borrow_mut() = value;
        Ok(())
    }
}
