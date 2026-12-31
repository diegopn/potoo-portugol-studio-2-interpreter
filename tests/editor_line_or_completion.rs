use potoo_portugol_interpreter::{editor_declared_identifiers, recoverable_statement_range};

#[test]
fn completion_uses_native_scopes_and_omits_unverified_declarations() {
    let complete = "programa {\n inteiro a, b\n funcao inteiro soma(inteiro x, inteiro y) {\n  inteiro local\n  retorne x + y\n }\n}";
    assert_eq!(
        editor_declared_identifiers(complete),
        ["a", "b", "soma", "x", "y", "local"]
    );
    let incomplete = "programa {\n funcao inicio() {\n  inteiro a, b\n  inteiro quebrado =";
    assert_eq!(
        editor_declared_identifiers(incomplete),
        ["inicio", "a", "b"]
    );
    let comments =
        "programa {\n funcao inicio() { escreva(\"inteiro falso\") // inteiro outro\n }\n}";
    assert_eq!(editor_declared_identifiers(comments), ["inicio"]);
}

#[test]
fn recovery_preserves_structures_and_continuations() {
    let source = "programa {\n funcao inicio() {\n  inteiro a = 1 + * 2\n  escreva(\";{}\") @\n  se (verdadeiro) {\n  }\n }\n}";
    let range = recoverable_statement_range(source, 3, 18).unwrap();
    assert_eq!(&source[range], "inteiro a = 1 + * 2");
    let range = recoverable_statement_range(source, 4, 17).unwrap();
    assert_eq!(&source[range], "escreva(\";{}\") @");
    assert!(recoverable_statement_range(source, 5, 3).is_none());
    let continuation = "programa {\n funcao inicio() {\n  inteiro a =\n  escreva(1)\n }\n}";
    assert!(recoverable_statement_range(continuation, 4, 3).is_none());
}

#[test]
fn completion_keeps_first_occurrence_across_scopes() {
    let source =
        "programa {\n funcao inicio() { inteiro valor }\n funcao outra() { inteiro valor }\n}";
    assert_eq!(
        editor_declared_identifiers(source),
        ["inicio", "valor", "outra"]
    );
}
