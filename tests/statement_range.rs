use potoo_portugol_interpreter::statement_range;

fn selected(source: &str, line: usize, column: usize) -> Option<&str> {
    statement_range(source, line, column).map(|range| &source[range])
}

#[test]
fn selects_invalid_tokens_after_unicode_and_ignores_comments_and_strings() {
    let source = "programa {\r\n funcao inicio() {\r\n  escreva(\"ação } // literal\")\r\n  /* } funcao */ @\r\n  escreva(\"depois\")\r\n }\r\n}";
    assert_eq!(selected(source, 4, 17), Some("@"));
    assert_eq!(selected(source, 5, 4), Some("escreva(\"depois\")"));
    assert_eq!(
        selected(source, 3, 14),
        Some("escreva(\"ação } // literal\")")
    );
}

#[test]
fn groups_multiline_expressions_and_for_headers() {
    let source = "para (inteiro i = 0; i < 3; i++)\n escreva(\n  1 +\n  @\n )\n";
    assert_eq!(
        selected(source, 1, 23),
        Some("para (inteiro i = 0; i < 3; i++)")
    );
    assert_eq!(selected(source, 4, 3), Some("escreva(\n  1 +\n  @\n )"));
}

#[test]
fn rejects_unbalanced_expressions_and_bare_carriage_returns() {
    assert_eq!(selected("escreva(\n @\n", 2, 2), None);
    assert_eq!(selected("programa {\r @\r}", 2, 2), None);
    assert_eq!(selected("escreva(1)", 0, 1), None);
}
