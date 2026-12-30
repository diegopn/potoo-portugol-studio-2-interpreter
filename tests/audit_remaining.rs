use potoo_portugol_interpreter::{DiagnosticKind, RuntimeIo, execute};

#[derive(Default)]
struct Output(String);
impl RuntimeIo for Output {
    fn write(&mut self, text: &str) {
        self.0.push_str(text);
    }
    fn read_line(&mut self) -> Result<String, String> {
        Err("sem entrada".into())
    }
}

#[test]
fn breaks_and_missing_switch_cases_do_not_initialize_variables() {
    for body in [
        "inteiro x faca { pare x = 1 } enquanto (falso) escreva(x)",
        "inteiro x escolha (1) { caso 2: x = 9 pare } escreva(x)",
        "inteiro x escolha (1) { caso 1: se (verdadeiro) { pare } x = 9 pare caso contrario: x = 2 } escreva(x)",
    ] {
        let source = format!("programa {{ funcao inicio() {{ {body} }} }}");
        let mut out = Output::default();
        let diagnostics = execute(&source, &mut out).unwrap_err();
        assert_eq!(diagnostics[0].kind, DiagnosticKind::Type);
        assert!(out.0.is_empty());
    }
}

#[test]
fn fallthrough_and_returns_cover_all_switch_entries() {
    let source = "programa { funcao inteiro f(inteiro a) { escolha(a) { caso 1: caso 2: retorne 1 caso contrario: retorne 2 } } funcao inicio() { escreva(f(1), f(3)) } }";
    let mut out = Output::default();
    execute(source, &mut out).unwrap();
    assert_eq!(out.0, "12");
}
