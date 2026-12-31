// Parse only source accepted by the native parser. Endings are used solely
// for editor suggestions and are never executed.
fn completion_program(source: &str) -> Option<crate::ast::Program> {
    if let Ok(program) = crate::parse(source) {
        return Some(program);
    }
    let mut end = source.len();
    for _ in 0..16 {
        let prefix = &source[..end];
        let mut error_line = 0;
        for ending in &["}", "}\n}", "}\n}\n}", "() {}\n}"] {
            match crate::parse(&format!("{prefix}\n{ending}")) {
                Ok(program) => return Some(program),
                Err(diagnostics) => {
                    for diagnostic in diagnostics {
                        error_line = error_line.max(diagnostic.line);
                    }
                }
            }
        }
        let line_start = prefix
            .match_indices('\n')
            .take(error_line.saturating_sub(1))
            .last()
            .map_or(0, |(index, _)| index + 1);
        if line_start == 0 {
            return None;
        }
        end = if line_start < end {
            line_start
        } else {
            prefix[..line_start - 1]
                .rfind('\n')
                .map_or(0, |index| index + 1)
        };
        if end == 0 {
            return None;
        }
    }
    None
}

/// Names available to completion, in source order. Unverified fragments are omitted.
pub fn editor_declared_identifiers(source: &str) -> Vec<String> {
    let Some(program) = completion_program(source) else {
        return Vec::new();
    };
    let mut declarations = Vec::new();
    for statement in &program.statements {
        collect_declarations(statement, &mut declarations);
    }
    for function in &program.functions {
        declarations.push((function.line, function.column, function.name.as_str()));
        for parameter in &function.parameters {
            declarations.push((function.line, function.column, parameter.name.as_str()));
        }
        collect_declarations(&function.body, &mut declarations);
    }
    declarations.sort_by_key(|(line, column, _)| (*line, *column));
    let mut seen = std::collections::HashSet::new();
    declarations
        .into_iter()
        .filter_map(|(_, _, name)| seen.insert(name).then(|| name.to_owned()))
        .collect()
}
fn collect_declarations<'a>(
    statement: &'a crate::ast::Statement,
    declarations: &mut Vec<(usize, usize, &'a str)>,
) {
    use crate::ast::StatementKind;

    match &statement.kind {
        StatementKind::Variables(variables) => {
            for variable in variables {
                declarations.push((statement.line, statement.column, variable.name.as_str()));
            }
        }
        StatementKind::Block(statements) => {
            for statement in statements {
                collect_declarations(statement, declarations);
            }
        }
        StatementKind::If {
            then_branch,
            else_branch,
            ..
        } => {
            collect_declarations(then_branch, declarations);
            if let Some(branch) = else_branch {
                collect_declarations(branch, declarations);
            }
        }
        StatementKind::While { body, .. } | StatementKind::DoWhile { body, .. } => {
            collect_declarations(body, declarations);
        }
        StatementKind::For {
            initializer, body, ..
        } => {
            if let Some(initializer) = initializer {
                collect_declarations(initializer, declarations);
            }
            collect_declarations(body, declarations);
        }
        StatementKind::Switch { cases, .. } => {
            for case in cases {
                for statement in &case.body {
                    collect_declarations(statement, declarations);
                }
            }
        }
        StatementKind::Expression(_) | StatementKind::Return(_) | StatementKind::Break => {}
    }
}
