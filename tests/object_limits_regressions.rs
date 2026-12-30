use potoo_portugol_interpreter::{ExecutionOptions, RuntimeIo, execute_with_options};

#[derive(Default)]
struct Output(String);

impl RuntimeIo for Output {
    fn write(&mut self, text: &str) {
        self.0.push_str(text);
    }

    fn read_line(&mut self) -> Result<String, String> {
        Err("unexpected input".into())
    }
}

fn run(
    body: &str,
    options: ExecutionOptions,
) -> (
    String,
    Result<(), Vec<potoo_portugol_interpreter::Diagnostic>>,
) {
    let source = format!("programa {{ inclua biblioteca Objetos funcao inicio() {{ {body} }} }}");
    let mut output = Output::default();
    let result = execute_with_options(&source, &mut output, options);
    (output.0, result)
}

#[test]
fn object_values_and_handles_are_bounded_and_released() {
    let options = ExecutionOptions {
        max_array_elements: 4,
        ..ExecutionOptions::default()
    };
    let (output, result) = run(
        "inteiro o=Objetos.criar_objeto()          Objetos.atribuir_propriedade(o,\"a\",1)          Objetos.atribuir_propriedade(o,\"b\",2)          Objetos.atribuir_propriedade(o,\"c\",3)          Objetos.atribuir_propriedade(o,\"a\",4)          escreva(Objetos.obter_propriedade_tipo_inteiro(o,\"a\"))          Objetos.liberar_objeto(o)          escreva(Objetos.criar_objeto())",
        options,
    );
    result.unwrap();
    assert_eq!(output, "40");

    for body in [
        "Objetos.criar_objeto() Objetos.criar_objeto() Objetos.criar_objeto() Objetos.criar_objeto() Objetos.criar_objeto()",
        "inteiro o=Objetos.criar_objeto() Objetos.atribuir_propriedade(o,\"a\",1) Objetos.atribuir_propriedade(o,\"b\",2) Objetos.atribuir_propriedade(o,\"c\",3) Objetos.atribuir_propriedade(o,\"d\",4)",
        r#"Objetos.criar_objeto_via_json("{\"a\":[1,2]}") Objetos.criar_objeto()"#,
    ] {
        let (_, result) = run(body, options);
        assert!(result.unwrap_err()[0].message.contains("limite"));
    }
}

#[test]
fn shared_objects_count_once_and_survive_parent_release() {
    let options = ExecutionOptions {
        max_array_elements: 4,
        ..ExecutionOptions::default()
    };
    let (output, result) = run(
        r#"inteiro pai=Objetos.criar_objeto_via_json("{\"filho\":{\"x\":1}}")
           inteiro filho=Objetos.obter_propriedade_tipo_objeto(pai,"filho")
           inteiro alias=Objetos.obter_propriedade_tipo_objeto(pai,"filho")
           Objetos.liberar_objeto(pai)
           escreva(Objetos.obter_propriedade_tipo_inteiro(0,"x"),"|",Objetos.obter_propriedade_tipo_inteiro(1,"x"))
           Objetos.liberar()
           escreva(Objetos.criar_objeto())"#,
        options,
    );
    result.unwrap();
    assert_eq!(output, "1|10");

    let (_, result) = run(
        r#"inteiro pai=Objetos.criar_objeto_via_json("{\"filho\":{\"x\":1}}")
           Objetos.obter_propriedade_tipo_objeto(pai,"filho")
           Objetos.obter_propriedade_tipo_objeto(pai,"filho")
           Objetos.obter_propriedade_tipo_objeto(pai,"filho")
           Objetos.obter_propriedade_tipo_objeto(pai,"filho")"#,
        options,
    );
    assert!(result.unwrap_err()[0].message.contains("limite"));
}

#[test]
fn json_serialization_respects_string_limit() {
    let options = ExecutionOptions {
        max_string_bytes: 16,
        ..ExecutionOptions::default()
    };
    let (_, result) = run(
        r#"inteiro o=Objetos.criar_objeto()
           Objetos.atribuir_propriedade(o,"a","1234567890")
           Objetos.obter_json(o)"#,
        options,
    );
    assert!(
        result.unwrap_err()[0]
            .message
            .contains("limite de 16 bytes")
    );

    let (output, result) = run(
        "inteiro o=Objetos.criar_objeto() escreva(Objetos.obter_json(o))",
        options,
    );
    result.unwrap();
    assert_eq!(output, "{}");
}

#[test]
fn long_text_search_can_stop_during_the_operation() {
    struct Stopping {
        checks: usize,
        output: String,
    }
    impl RuntimeIo for Stopping {
        fn write(&mut self, text: &str) {
            self.output.push_str(text);
        }
        fn read_line(&mut self) -> Result<String, String> {
            Err("unexpected input".into())
        }
        fn should_stop(&mut self) -> bool {
            self.checks += 1;
            self.checks >= 5
        }
    }
    let source = format!(
        "programa {{ inclua biblioteca Texto funcao inicio() {{ escreva(Texto.posicao_texto(\"b\",\"{}\",0)) }} }}",
        "a".repeat(30_000)
    );
    let mut io = Stopping {
        checks: 0,
        output: String::new(),
    };
    execute_with_options(&source, &mut io, ExecutionOptions::default()).unwrap();
    assert_eq!(io.checks, 5);
    assert!(io.output.is_empty());
}
