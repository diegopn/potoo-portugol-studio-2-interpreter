use potoo_portugol_interpreter::constant_index_violations;

#[test]
fn checks_literal_indices_using_native_declarations() {
    let source =
        "programa {\n funcao inicio() {\n  inteiro dados[3][2]\n  escreva(dados[3][4])\n }\n}";
    let violations = constant_index_violations(source);
    assert_eq!(
        violations
            .iter()
            .map(|v| (v.index, v.lower_bound, v.upper_bound))
            .collect::<Vec<_>>(),
        [(3, 0, 2), (4, 0, 1)]
    );
    assert!(
        violations
            .iter()
            .all(|v| v.name == "dados" && v.line > 0 && v.column > 0)
    );
}

#[test]
fn incomplete_sources_and_non_indices_do_not_produce_findings() {
    assert!(constant_index_violations("dados[999]").is_empty());
    let source =
        "programa {\n funcao inicio() {\n  inteiro dados[3][2]\n  escreva(dados[3][4])\n }\n}";
    let valid = source
        .replace("dados[3][4]", "dados[1][1]")
        .replace("dados[0, 5]", "dados[1, 2]");
    assert!(constant_index_violations(&valid).is_empty());
}
