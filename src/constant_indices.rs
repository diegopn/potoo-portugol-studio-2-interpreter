use std::collections::HashMap;

/// A statically known index outside the bounds of a declared array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantIndexViolation {
    pub name: String,
    pub index: i64,
    pub lower_bound: i64,
    pub upper_bound: i64,
    pub line: usize,
    pub column: usize,
}

// The public result has no scope information. Ambiguous names are omitted.
type Bounds = HashMap<String, Option<Vec<(i64, i64)>>>;

fn declare(bounds: &mut Bounds, name: &str, dimensions: Option<Vec<(i64, i64)>>) {
    bounds
        .entry(name.to_owned())
        .and_modify(|entry| *entry = None)
        .or_insert(dimensions);
}

fn check(
    bounds: &Bounds,
    name: &str,
    indices: &[i64],
    line: usize,
    column: usize,
    output: &mut Vec<ConstantIndexViolation>,
) {
    let Some(Some(dimensions)) = bounds.get(&name.to_owned()) else {
        return;
    };
    for (&index, &(lower_bound, upper_bound)) in indices.iter().zip(dimensions) {
        if !(lower_bound..=upper_bound).contains(&index) {
            output.push(ConstantIndexViolation {
                name: name.to_owned(),
                index,
                lower_bound,
                upper_bound,
                line,
                column,
            });
        }
    }
}

use crate::ast::*;

fn integer(expression: &Expression) -> Option<i64> {
    match &expression.kind {
        ExpressionKind::Integer(value) => Some(*value),
        ExpressionKind::Unary {
            operator: UnaryOperator::Negate,
            operand,
        } => integer(operand)?.checked_neg(),
        ExpressionKind::Unary {
            operator: UnaryOperator::Positive,
            operand,
        } => integer(operand),
        _ => None,
    }
}

/// Reports only literal indices against unambiguous declarations in a complete program.
/// Invalid programs return no findings.
pub fn constant_index_violations(source: &str) -> Vec<ConstantIndexViolation> {
    let Ok(program) = crate::parse(source) else {
        return Vec::new();
    };
    let mut bounds = Bounds::new();
    let mut statements: Vec<_> = program.statements.iter().collect();
    for function in &program.functions {
        for parameter in &function.parameters {
            declare(&mut bounds, &parameter.name, None);
        }
        statements.push(&function.body);
    }
    let mut expressions = Vec::new();
    while let Some(statement) = statements.pop() {
        match &statement.kind {
            StatementKind::Block(body) => statements.extend(body),
            StatementKind::Variables(variables) => {
                for variable in variables {
                    let dims = variable
                        .dimensions
                        .iter()
                        .map(|dim| {
                            let size = integer(dim.as_ref()?)?;
                            size.checked_sub(1)
                                .filter(|_| size > 0)
                                .map(|upper| (0, upper))
                        })
                        .collect::<Option<Vec<_>>>();
                    declare(&mut bounds, &variable.name, dims);
                    expressions.extend(variable.initializer.iter());
                }
            }
            StatementKind::Expression(expression) => expressions.push(expression),
            StatementKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                expressions.push(condition);
                statements.push(then_branch);
                statements.extend(else_branch.iter().map(Box::as_ref));
            }
            StatementKind::While { condition, body }
            | StatementKind::DoWhile { condition, body } => {
                expressions.push(condition);
                statements.push(body);
            }
            StatementKind::For {
                initializer,
                condition,
                increment,
                body,
            } => {
                statements.extend(initializer.iter().map(Box::as_ref));
                expressions.extend(condition.iter());
                expressions.extend(increment.iter());
                statements.push(body);
            }
            StatementKind::Switch { expression, cases } => {
                expressions.push(expression);
                for case in cases {
                    expressions.extend(case.value.iter());
                    statements.extend(&case.body);
                }
            }
            StatementKind::Return(value) => expressions.extend(value.iter()),
            StatementKind::Break => {}
        }
    }
    let mut output = Vec::new();
    while let Some(expression) = expressions.pop() {
        match &expression.kind {
            ExpressionKind::Index { .. } => {
                let mut target = expression;
                let mut indices = Vec::new();
                while let ExpressionKind::Index {
                    target: inner,
                    index,
                } = &target.kind
                {
                    indices.push(index.as_ref());
                    target = inner;
                }
                indices.reverse();
                if let ExpressionKind::Variable(name) = &target.kind {
                    if let Some(values) = indices
                        .iter()
                        .map(|index| integer(index))
                        .collect::<Option<Vec<_>>>()
                    {
                        check(
                            &bounds,
                            name,
                            &values,
                            target.line,
                            target.column,
                            &mut output,
                        );
                    }
                } else {
                    expressions.push(target);
                }
                expressions.extend(indices);
            }
            ExpressionKind::ArrayLiteral(values) => expressions.extend(values),
            ExpressionKind::Unary { operand, .. } => expressions.push(operand),
            ExpressionKind::Binary { left, right, .. } => {
                expressions.extend([left.as_ref(), right.as_ref()])
            }
            ExpressionKind::Assign { target, value, .. } => {
                expressions.extend([target.as_ref(), value.as_ref()])
            }
            ExpressionKind::Call { callee, arguments } => {
                expressions.push(callee);
                expressions.extend(arguments);
            }
            ExpressionKind::Member { target, .. }
            | ExpressionKind::Postfix { target, .. }
            | ExpressionKind::Prefix { target, .. } => expressions.push(target),
            _ => {}
        }
    }
    output.sort_by_key(|item| (item.line, item.column));
    output
}
