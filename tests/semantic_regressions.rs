use potoo_portugol_interpreter::{DiagnosticKind, RuntimeIo, execute, parse};

#[derive(Default)]
struct Output(String);

impl RuntimeIo for Output {
    fn write(&mut self, text: &str) {
        self.0.push_str(text);
    }

    fn read_line(&mut self) -> Result<String, String> {
        Err("unexpected input".to_owned())
    }
}

fn rejects_semantically(source: &str) {
    let mut io = Output::default();
    let diagnostics = execute(source, &mut io).expect_err("program must fail semantic analysis");
    assert_eq!(diagnostics[0].kind, DiagnosticKind::Type, "{diagnostics:?}");
}

#[test]
fn resolves_library_aliases_and_local_declarations_before_execution() {
    let source = r#"programa {
inclua biblioteca Texto --> t
funcao inicio() {
  cadeia original = "texto"
  cadeia convertido = t.caixa_alta(original)
  escreva(convertido)
}
}"#;
    let mut io = Output::default();

    execute(source, &mut io).expect("the local declaration and library alias should resolve");

    assert_eq!(io.0, "TEXTO");
}

#[test]
fn parse_remains_syntax_only_while_execution_checks_break_context() {
    let source = "programa { funcao inicio() { pare } }";
    assert!(parse(source).is_ok());
    rejects_semantically(source);
}

#[test]
fn catches_unknown_function_inside_an_unreachable_branch() {
    rejects_semantically("programa { funcao inicio() { se (falso) { funcao_inexistente() } } }");
}

#[test]
fn catches_constant_writes_inside_an_unreachable_branch_before_output() {
    rejects_semantically(
        "programa { const inteiro resposta = 42 funcao inicio() { escreva(resposta) se (falso) { resposta = 43 } } }",
    );
}

#[test]
fn catches_uninitialized_local_reads() {
    rejects_semantically("programa { funcao inicio() { inteiro resposta escreva(resposta) } }");
}

#[test]
fn catches_non_void_functions_with_a_missing_return_path() {
    rejects_semantically(
        "programa { funcao inteiro valor() { se (verdadeiro) { retorne 1 } } funcao inicio() {} }",
    );
}

#[test]
fn catches_duplicate_local_variables_and_invalid_dimensions() {
    rejects_semantically("programa { funcao inicio() { inteiro valor inteiro valor } }");
    rejects_semantically("programa { funcao inicio() { inteiro valores[0] } }");
}

#[test]
fn catches_unknown_libraries_and_builtin_functions_in_dead_code() {
    rejects_semantically("programa { inclua biblioteca Inexistente funcao inicio() {} }");
    rejects_semantically(
        "programa { inclua biblioteca Texto funcao inicio() { se (falso) { Texto.funcao_inexistente() } } }",
    );
}

#[test]
fn rejects_incompatible_reference_arguments_statically() {
    rejects_semantically(
        "programa { funcao vazio alterar(inteiro &valor) { valor = 1 } funcao inicio() { real valor = 0 alterar(valor) } }",
    );
}

#[test]
fn uppercase_type_spelling_is_an_undeclared_identifier() {
    rejects_semantically("programa { funcao inicio() { Inteiro valor = 1 } }");
}

#[test]
fn void_variables_and_parameters_are_rejected_by_semantic_analysis() {
    let variable = "programa { funcao inicio() { vazio valor } }";
    assert!(parse(variable).is_ok());
    rejects_semantically(variable);
    rejects_semantically("programa { funcao alterar(vazio valor) {} funcao inicio() {} }");
}

#[test]
fn library_modules_functions_constants_and_builtins_are_case_sensitive() {
    rejects_semantically("programa { inclua biblioteca texto funcao inicio() {} }");
    rejects_semantically(
        "programa { inclua biblioteca Texto --> t funcao inicio() { escreva(T.numero_caracteres(\"x\")) } }",
    );
    rejects_semantically(
        "programa { inclua biblioteca Texto funcao inicio() { escreva(Texto.NUMERO_CARACTERES(\"x\")) } }",
    );
    rejects_semantically(
        "programa { inclua biblioteca Matematica funcao inicio() { escreva(Matematica.pi) } }",
    );
    rejects_semantically(
        "programa { inclua biblioteca Teclado funcao inicio() { escreva(Teclado.tecla_enter) } }",
    );
    rejects_semantically(
        "programa { inclua biblioteca Graficos funcao inicio() { escreva(Graficos.cor_preto) } }",
    );
    rejects_semantically(
        "programa { inclua biblioteca Graficos funcao inicio() { escreva(Graficos.obter_rgb(0, 0)) } }",
    );
    rejects_semantically("programa { funcao inicio() { ESCREVA(1) } }");
}

#[test]
fn rejects_duplicate_function_signatures_even_with_a_different_return_type() {
    rejects_semantically(
        "programa { funcao inteiro converter(inteiro valor) { retorne valor } funcao real converter(inteiro outro) { retorne outro } funcao inicio() {} }",
    );
}

#[test]
fn short_circuit_and_reference_calls_only_initialize_when_guaranteed() {
    rejects_semantically(
        "programa { funcao logico marca(inteiro &x){x=1 retorne verdadeiro} funcao inicio(){inteiro x se(falso e marca(x)){} escreva(x)} }",
    );
    rejects_semantically(
        "programa { funcao muda(inteiro &x){} funcao inicio(){inteiro x muda(x) escreva(x)} }",
    );
    rejects_semantically(
        "programa { funcao muda(inteiro &x, logico b){se(b){x=1}} funcao inicio(){inteiro x muda(x,falso) escreva(x)} }",
    );
    let mut io = Output::default();
    execute(
        "programa { funcao muda(inteiro &x){x=1} funcao inicio(){inteiro x muda(x) escreva(x)} }",
        &mut io,
    )
    .unwrap();
    assert_eq!(io.0, "1");
}

#[test]
fn whole_arrays_and_invalid_entry_signatures_fail_before_effects() {
    rejects_semantically("programa { funcao inicio(){inteiro a[1] leia(a)} }");
    let mut io = Output::default();
    assert!(
        execute(
            "programa { inteiro x=1 escreva(\"efeito\") funcao inicio(inteiro n){} }",
            &mut io
        )
        .is_err()
    );
    assert!(io.0.is_empty());
}

#[test]
fn overloads_select_value_or_reference_without_rejecting_literals() {
    let mut io = Output::default();
    execute("programa { funcao inteiro f(inteiro &a){retorne a} funcao inteiro f(real a){retorne 2} funcao inicio(){escreva(f(1.5))} }", &mut io).unwrap();
    assert_eq!(io.0, "2");
}
