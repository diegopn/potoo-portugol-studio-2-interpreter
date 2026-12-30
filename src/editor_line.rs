use crate::ast::*;

/// Structural information for a source line. Locations are one-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorConstruct {
    Program,
    Function,
    Procedure,
    VariableDeclaration,
    Assignment,
    Call,
    MethodCall,
    Import,
    Input,
    Output,
    Decision,
    Loop,
    Return,
    Unrecognized,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorCall {
    pub receiver: Option<String>,
    pub member: String,
    pub arguments: Vec<String>,
    pub library: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorDimension {
    pub lower_bound: Option<i64>,
    pub upper_bound: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSymbol {
    pub name: String,
    pub type_name: String,
    pub is_constant: bool,
    pub by_reference: bool,
    pub dimensions: Vec<EditorDimension>,
    pub initializer: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLineAnalysis {
    pub line: usize,
    pub column: usize,
    pub construct: EditorConstruct,
    pub name: Option<String>,
    pub return_type: Option<String>,
    pub parameters: Vec<EditorSymbol>,
    pub variables: Vec<EditorSymbol>,
    pub call: Option<EditorCall>,
}

/// Inspects a line of an already parsed program, including nested statements.
pub fn editor_line(
    program: &Program,
    source: &str,
    line: usize,
) -> Option<EditorLineAnalysis> {
    if source.lines().nth(line.saturating_sub(1)).is_some_and(|row| row.trim_start().starts_with("programa"))
        && let Some(token) = crate::lexer::lex_for_editor(source).iter().find(|token| {
            token.line == line && matches!(&token.kind, crate::lexer::TokenKind::Identifier(word) if word == "programa")
        }) {
        return Some(empty_program(line, token.column));
    }
    if let Some(function) = program
        .functions
        .iter()
        .find(|function| function.line == line)
    {
        return Some(analyze_function(function));
    }

    let mut analysis = None;
    for function in &program.functions {
        if let Some(mut found) = analyze_statement(&function.body, line) {
            if found.construct == EditorConstruct::Return {
                found.return_type = Some(function.return_type.map_or_else(
                    || "vazio".to_owned(),
                    |data_type| type_name(data_type).to_owned(),
                ));
            }
            analysis = Some(found);
            break;
        }
    }
    let mut analysis = analysis.or_else(|| analyze_statements(&program.statements, line))?;
    if let Some(call) = analysis.call.as_mut() {
        call.library = call.receiver.as_deref().and_then(|receiver| {
            program
                .libraries
                .iter()
                .find(|library| {
                    library.name == receiver || library.alias.as_deref() == Some(receiver)
                })
                .map(|library| library.name.clone())
        });
        call.arguments =
            crate::call_arguments(source, analysis.line, analysis.column);
    }
    Some(analysis)
}

fn analyze_function(function: &Function) -> EditorLineAnalysis {
    EditorLineAnalysis {
        line: function.line,
        column: function.column,
        construct: EditorConstruct::Function,
        name: Some(function.name.clone()),
        return_type: Some(function.return_type.map_or_else(
            || "vazio".to_owned(),
            |data_type| type_name(data_type).to_owned(),
        )),
        parameters: function
            .parameters
            .iter()
            .map(|parameter| EditorSymbol {
                name: parameter.name.clone(),
                type_name: type_name(parameter.ty).to_owned(),
                is_constant: false,
                by_reference: parameter.by_reference,
                dimensions: (0..parameter.dimensions)
                    .map(|_| EditorDimension {
                        lower_bound: None,
                        upper_bound: None,
                    })
                    .collect(),
                initializer: None,
            })
            .collect(),
        variables: Vec::new(),
        call: None,
    }
}

fn analyze_statements(statements: &[Statement], line: usize) -> Option<EditorLineAnalysis> {
    statements
        .iter()
        .find_map(|statement| analyze_statement(statement, line))
}

fn analyze_statement(statement: &Statement, line: usize) -> Option<EditorLineAnalysis> {
    // A block's opening brace can be on a line of its own or share a line
    // with its first statement. Select the contained statement when present.
    if let StatementKind::Block(statements) = &statement.kind {
        return analyze_statements(statements, line);
    }
    if statement.line == line {
        if let StatementKind::Variables(variables) = &statement.kind {
            return Some(EditorLineAnalysis {
                line,
                column: statement.column,
                construct: EditorConstruct::VariableDeclaration,
                name: None,
                return_type: None,
                parameters: Vec::new(),
                variables: variables.iter().map(source_variable).collect(),
                call: None,
            });
        }

        let construct = match &statement.kind {
            StatementKind::Expression(expression) => expression_construct(expression),
            StatementKind::If { .. } | StatementKind::Switch { .. } => EditorConstruct::Decision,
            StatementKind::While { .. }
            | StatementKind::DoWhile { .. }
            | StatementKind::For { .. } => EditorConstruct::Loop,
            StatementKind::Return(_) => EditorConstruct::Return,
            _ => EditorConstruct::Other,
        };
        return Some(EditorLineAnalysis {
            line,
            column: statement.column,
            construct,
            name: match &statement.kind {
                StatementKind::Expression(expression)
                    if matches!(construct, EditorConstruct::Input | EditorConstruct::Output) =>
                {
                    expression_command(expression)
                }
                StatementKind::Expression(Expression {
                    kind: ExpressionKind::Assign { target, .. },
                    ..
                }) => expression_name(target),
                StatementKind::If { .. } => Some("se".to_owned()),
                StatementKind::Switch { .. } => Some("escolha".to_owned()),
                StatementKind::While { .. } => Some("enquanto".to_owned()),
                StatementKind::DoWhile { .. } => Some("faca".to_owned()),
                StatementKind::For { .. } => Some("para".to_owned()),
                _ => None,
            },
            return_type: None,
            parameters: Vec::new(),
            variables: Vec::new(),
            call: match &statement.kind {
                StatementKind::Expression(Expression {
                    kind: ExpressionKind::Call { callee, .. },
                    ..
                }) if matches!(
                    construct,
                    EditorConstruct::Call | EditorConstruct::MethodCall
                ) =>
                {
                    match &callee.kind {
                        ExpressionKind::Variable(name) => {
                            Some(EditorCall {
                                receiver: None,
                                member: name.clone(),
                                arguments: Vec::new(),
                                library: None,
                            })
                        }
                        ExpressionKind::Member { target, name } => {
                            expression_name(target).map(|receiver| {
                                EditorCall {
                                    receiver: Some(receiver),
                                    member: name.clone(),
                                    arguments: Vec::new(),
                                    library: None,
                                }
                            })
                        }
                        _ => None,
                    }
                }
                _ => None,
            },
        });
    }

    match &statement.kind {
        StatementKind::Block(statements) => analyze_statements(statements, line),
        StatementKind::If {
            then_branch,
            else_branch,
            ..
        } => analyze_statement(then_branch, line).or_else(|| {
            else_branch
                .as_deref()
                .and_then(|branch| analyze_statement(branch, line))
        }),
        StatementKind::While { body, .. } | StatementKind::DoWhile { body, .. } => {
            analyze_statement(body, line)
        }
        StatementKind::For {
            initializer, body, ..
        } => initializer
            .as_deref()
            .and_then(|statement| analyze_statement(statement, line))
            .or_else(|| analyze_statement(body, line)),
        StatementKind::Switch { cases, .. } => cases
            .iter()
            .find_map(|case| analyze_statements(&case.body, line)),
        StatementKind::Variables(_)
        | StatementKind::Expression(_)
        | StatementKind::Return(_)
        | StatementKind::Break => None,
    }
}

fn expression_construct(expression: &Expression) -> EditorConstruct {
    match &expression.kind {
        ExpressionKind::Assign { .. } => EditorConstruct::Assignment,
        ExpressionKind::Call { callee, .. } => match &callee.kind {
            ExpressionKind::Variable(name) if name.eq_ignore_ascii_case("leia") => {
                EditorConstruct::Input
            }
            ExpressionKind::Variable(name)
                if name.eq_ignore_ascii_case("escreva")
                    || name.eq_ignore_ascii_case("escreval") =>
            {
                EditorConstruct::Output
            }
            ExpressionKind::Member { .. } => EditorConstruct::MethodCall,
            _ => EditorConstruct::Call,
        },
        _ => EditorConstruct::Other,
    }
}

fn expression_command(expression: &Expression) -> Option<String> {
    let ExpressionKind::Call { callee, .. } = &expression.kind else {
        return None;
    };
    match &callee.kind {
        ExpressionKind::Variable(name) | ExpressionKind::Member { name, .. } => Some(name.clone()),
        _ => None,
    }
}

fn expression_name(expression: &Expression) -> Option<String> {
    match &expression.kind {
        ExpressionKind::Variable(name) => Some(name.clone()),
        ExpressionKind::Member { target, name } => {
            Some(format!("{}.{}", expression_name(target)?, name))
        }
        ExpressionKind::Index { target, .. } => expression_name(target),
        _ => None,
    }
}

fn source_variable(variable: &Variable) -> EditorSymbol {
    EditorSymbol {
        name: variable.name.clone(),
        type_name: type_name(variable.ty).to_owned(),
        is_constant: variable.is_constant,
        by_reference: false,
        dimensions: variable
            .dimensions
            .iter()
            .map(|dimension| match dimension {
                Some(expression) => EditorDimension {
                    lower_bound: Some(0),
                    upper_bound: match expression.kind {
                        ExpressionKind::Integer(size) => Some(size.saturating_sub(1)),
                        _ => None,
                    },
                },
                None => EditorDimension {
                    lower_bound: None,
                    upper_bound: None,
                },
            })
            .collect(),
        initializer: variable.initializer.as_ref().map(expression_text),
    }
}

fn expression_text(expression: &Expression) -> String {
    match &expression.kind {
        ExpressionKind::Integer(value) => value.to_string(),
        ExpressionKind::Real(value) => value.to_string(),
        ExpressionKind::Logical(value) => if *value { "verdadeiro" } else { "falso" }.to_owned(),
        ExpressionKind::Character(value) => format!("'{value}'"),
        ExpressionKind::String(value) => format!("\"{value}\""),
        ExpressionKind::ArrayLiteral(values) => format!(
            "{{{}}}",
            values
                .iter()
                .map(expression_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ExpressionKind::Variable(name) => name.clone(),
        _ => "expressão".to_owned(),
    }
}

fn type_name(data_type: Type) -> &'static str {
    match data_type {
        Type::Integer => "inteiro",
        Type::Real => "real",
        Type::Logical => "logico",
        Type::Character => "caracter",
        Type::String => "cadeia",
        Type::Void => "vazio",
    }
}

fn empty_program(line: usize, column: usize) -> EditorLineAnalysis {
    EditorLineAnalysis {
        line, column, construct: EditorConstruct::Program, name: None, return_type: None,
        parameters: Vec::new(), variables: Vec::new(), call: None,
    }
}
