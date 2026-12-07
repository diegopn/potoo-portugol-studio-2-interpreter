use super::*;

impl<'a> Analyzer<'a> {
    pub(super) fn lookup(&self, name: &str) -> Option<&VariableInfo> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    pub(super) fn mark_initialized(&mut self, name: &str) {
        if let Some(variable) = self
            .scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
        {
            variable.initialized = true;
        }
    }

    pub(super) fn mark_target_initialized(&mut self, target: &Expression) {
        match &target.kind {
            ExpressionKind::Variable(name) => self.mark_initialized(name),
            ExpressionKind::Index { .. } => {}
            _ => {}
        }
    }

    pub(super) fn error_at(
        &self,
        kind: DiagnosticKind,
        message: impl Into<String>,
        line: usize,
        column: usize,
    ) -> Diagnostic {
        Diagnostic::new(kind, message, line, column)
    }
}
