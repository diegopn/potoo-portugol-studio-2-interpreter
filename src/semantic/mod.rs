use std::collections::{HashMap, HashSet};

use crate::{Diagnostic, DiagnosticKind, ast::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ValueType {
    Scalar(Type),
    Array(Type, usize),
    Void,
    Unknown,
}

#[derive(Clone, Copy)]
pub(super) enum BuiltinArgument {
    Any,
    Integer,
    Real,
    Logical,
    Character,
    String,
    Array(Option<Type>, usize),
    ArrayReference(Option<Type>, usize),
}

impl BuiltinArgument {
    fn label(self) -> &'static str {
        match self {
            Self::Any => "valor",
            Self::Integer => "inteiro",
            Self::Real => "número",
            Self::Logical => "lógico",
            Self::Character => "caractere",
            Self::String => "cadeia",
            Self::Array(_, 1) | Self::ArrayReference(_, 1) => "vetor",
            Self::Array(_, _) | Self::ArrayReference(_, _) => "matriz",
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct VariableInfo {
    pub(super) ty: Type,
    pub(super) dimensions: usize,
    pub(super) is_constant: bool,
    pub(super) constant_integer: Option<i64>,
    pub(super) initialized: bool,
}

type Scopes = Vec<HashMap<String, VariableInfo>>;

#[derive(Default)]
struct Flow {
    normal: bool,
    breaks: Vec<Scopes>,
}

impl Flow {
    fn normal() -> Self {
        Self {
            normal: true,
            breaks: Vec::new(),
        }
    }
    fn stopped() -> Self {
        Self::default()
    }
}

fn merge_scopes(base: &Scopes, paths: &[Scopes]) -> Scopes {
    let mut merged = base.clone();
    if !paths.is_empty() {
        for (index, scope) in merged.iter_mut().enumerate() {
            for (name, variable) in scope {
                variable.initialized = paths.iter().all(|path| {
                    path.get(index)
                        .and_then(|scope| scope.get(name))
                        .is_some_and(|variable| variable.initialized)
                });
            }
        }
    }
    merged
}

pub(super) struct Analyzer<'a> {
    pub(super) program: &'a Program,
    pub(super) functions: HashMap<&'a str, Vec<&'a Function>>,
    pub(super) libraries: HashMap<String, String>,
    pub(super) scopes: Vec<HashMap<String, VariableInfo>>,
    pub(super) return_type: Option<Type>,
    pub(super) in_function: bool,
    pub(super) loop_depth: usize,
    pub(super) switch_depth: usize,
}

pub(super) fn analyze(program: &Program) -> Result<(), Vec<Diagnostic>> {
    Analyzer::new(program).analyze()
}

impl<'a> Analyzer<'a> {
    fn new(program: &'a Program) -> Self {
        let mut functions: HashMap<&str, Vec<&Function>> = HashMap::new();
        for function in &program.functions {
            functions.entry(&function.name).or_default().push(function);
        }
        let mut libraries = HashMap::new();
        for library in &program.libraries {
            libraries.insert(library.name.clone(), library.name.clone());
            if let Some(alias) = &library.alias {
                libraries.insert(alias.clone(), library.name.clone());
            }
        }
        Self {
            program,
            functions,
            libraries,
            scopes: vec![HashMap::new()],
            return_type: None,
            in_function: false,
            loop_depth: 0,
            switch_depth: 0,
        }
    }

    fn analyze(mut self) -> Result<(), Vec<Diagnostic>> {
        let mut library_symbols = HashSet::new();
        for library in &self.program.libraries {
            if !crate::catalog::LIBRARIES.contains(&library.name.as_str()) {
                return Err(vec![self.error_at(
                    DiagnosticKind::Type,
                    format!("biblioteca '{}' não encontrada", library.name),
                    1,
                    1,
                )]);
            }
            if !library_symbols.insert(library.name.as_str()) {
                return Err(vec![self.error_at(
                    DiagnosticKind::Type,
                    format!("biblioteca '{}' incluída mais de uma vez", library.name),
                    1,
                    1,
                )]);
            }
            if let Some(alias) = &library.alias
                && (!library_symbols.insert(alias.as_str()) || alias == &library.name)
            {
                return Err(vec![self.error_at(
                    DiagnosticKind::Type,
                    format!("apelido de biblioteca '{alias}' já utilizado"),
                    1,
                    1,
                )]);
            }
        }
        if !self.functions.contains_key(crate::ENTRY_POINT) {
            return Err(vec![self.error_at(
                DiagnosticKind::Type,
                "função 'inicio' não encontrada",
                1,
                1,
            )]);
        }
        if !self.functions[crate::ENTRY_POINT]
            .iter()
            .any(|function| function.parameters.is_empty())
        {
            let function = self.functions[crate::ENTRY_POINT][0];
            return Err(vec![self.error_at(
                DiagnosticKind::Type,
                "a execução exige uma função 'inicio' sem parâmetros",
                function.line,
                function.column,
            )]);
        }
        self.check_function_signatures()?;

        for statement in &self.program.statements {
            self.statement(statement)?;
        }
        for function in &self.program.functions {
            self.function(function)?;
        }
        Ok(())
    }

    fn check_function_signatures(&self) -> Result<(), Vec<Diagnostic>> {
        for (name, functions) in &self.functions {
            if is_reserved_function(name) {
                let function = functions[0];
                return Err(vec![self.error_at(
                    DiagnosticKind::Type,
                    format!("a função '{name}' é reservada para a linguagem"),
                    function.line,
                    function.column,
                )]);
            }
            for (index, function) in functions.iter().enumerate() {
                let duplicate_signature = functions[..index].iter().any(|previous| {
                    previous.parameters.len() == function.parameters.len()
                        && previous.parameters.iter().zip(&function.parameters).all(
                            |(previous, current)| {
                                previous.ty == current.ty
                                    && previous.dimensions == current.dimensions
                                    && previous.by_reference == current.by_reference
                            },
                        )
                });
                if duplicate_signature {
                    return Err(vec![self.error_at(
                        DiagnosticKind::Type,
                        format!("função '{name}' declarada mais de uma vez"),
                        function.line,
                        function.column,
                    )]);
                }
                let mut parameters = HashSet::new();
                for parameter in &function.parameters {
                    if parameter.ty == Type::Void {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            "parâmetro não pode ter tipo vazio",
                            function.line,
                            function.column,
                        )]);
                    }
                    if !parameters.insert(parameter.name.as_str()) {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            format!("parâmetro '{}' declarado mais de uma vez", parameter.name),
                            function.line,
                            function.column,
                        )]);
                    }
                    if parameter.dimensions > 2 {
                        return Err(vec![self.error_at(
                            DiagnosticKind::Type,
                            "vetores podem ter no máximo duas dimensões",
                            function.line,
                            function.column,
                        )]);
                    }
                }
            }
        }
        Ok(())
    }

    fn function(&mut self, function: &'a Function) -> Result<(), Vec<Diagnostic>> {
        let old_return_type = self.return_type;
        let old_in_function = self.in_function;
        self.return_type = function.return_type;
        self.in_function = true;
        self.scopes.push(HashMap::new());
        for parameter in &function.parameters {
            self.scopes.last_mut().expect("function scope").insert(
                parameter.name.clone(),
                VariableInfo {
                    ty: parameter.ty,
                    dimensions: parameter.dimensions,
                    is_constant: false,
                    constant_integer: None,
                    initialized: true,
                },
            );
        }
        let always_returns = match &function.body.kind {
            StatementKind::Block(statements) => self.sequence(statements)?,
            _ => self.statement(&function.body)?,
        };
        self.scopes.pop();
        self.return_type = old_return_type;
        self.in_function = old_in_function;
        if function.return_type.is_some()
            && (always_returns.normal || !always_returns.breaks.is_empty())
        {
            return Err(vec![self.error_at(
                DiagnosticKind::Type,
                format!(
                    "a função '{}' pode terminar sem retornar um valor",
                    function.name
                ),
                function.line,
                function.column,
            )]);
        }
        Ok(())
    }
}

mod builtins;
mod calls;
mod expressions;
mod helpers;
mod operators;
mod state;
mod statements;
mod types;

use builtins::*;
use helpers::*;

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn catalog_members_are_supported_by_semantic_analysis() {
        let program = crate::parse("programa { funcao inicio() {} }").unwrap();
        let analyzer = Analyzer::new(&program);
        for &library in crate::catalog::LIBRARIES {
            for &member in crate::catalog::library_members(library) {
                assert!(
                    builtin_signature(library, member).is_some()
                        || analyzer.constant_type(library, member).is_some(),
                    "{library}.{member}"
                );
            }
        }
    }
}
