use potoo_portugol_interpreter::{complete_debug_prefix, parse};

#[test]
fn closes_only_safe_scopes_and_rechecks_the_result() {
    let prefix = "programa {\n funcao inicio() {\n  se (verdadeiro) {\n   escreva(\"antes\")";
    assert!(parse(prefix).is_err());
    let completed = complete_debug_prefix(prefix).expect("conditional and main can be closed");
    assert!(completed.starts_with(prefix));
    assert!(parse(&completed).is_ok(), "{completed}");
}

#[test]
fn rejects_open_loops_routines_and_expressions() {
    for prefix in [
        "programa { funcao inicio() { enquanto (verdadeiro) { escreva(\"x\")",
        "programa { funcao inicio() { para (inteiro i = 0; i < 2; i++) { escreva(\"x\")",
        "programa { funcao inteiro f() { escreva(\"x\")",
        "programa { funcao inicio() { escreva(1 +",
        "programa { funcao inicio() { escreva(\"x\") @",
    ] {
        assert!(complete_debug_prefix(prefix).is_none(), "{prefix}");
    }
}

#[test]
fn keeps_completed_loops_without_synthesizing_a_loop_end() {
    let prefix = "programa { funcao inicio() { enquanto (falso) { escreva(\"x\") } escreva(\"y\")";
    let completed = complete_debug_prefix(prefix).expect("completed loop is valid");
    assert!(completed.starts_with(prefix));
    assert!(parse(&completed).is_ok(), "{completed}");
}
