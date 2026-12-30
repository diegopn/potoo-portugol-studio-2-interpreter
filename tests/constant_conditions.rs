use potoo_portugol_interpreter::constant_conditions;

#[test]
fn reports_only_direct_boolean_conditions_at_the_literal() {
    let source = "programa {\n funcao inicio() {\n  se (verdadeiro) {\n   escreva(1)\n  }\n  se (1 == 1) {\n   escreva(2)\n  }\n  se (falso) {\n   escreva(3)\n  }\n }\n}";
    let conditions = constant_conditions(source);
    assert_eq!(conditions.len(), 2, "{conditions:?}");
    assert!(conditions[0].value);
    assert!(!conditions[1].value);
    for condition in conditions {
        let line = source.lines().nth(condition.line - 1).unwrap();
        let tail: String = line.chars().skip(condition.column - 1).collect();
        let literal = tail
            .split(|c: char| !c.is_alphabetic())
            .next()
            .unwrap()
            .to_lowercase();
        assert!(
            matches!(
                literal.as_str(),
                "verdadeiro" | "falso" | "verdadero" | "true" | "false"
            ),
            "{tail}"
        );
    }
    assert!(constant_conditions("si verdadero").is_empty());
}
