use potoo_portugol_interpreter::{EditorConstruct as C, editor_line, parse};

#[test]
fn inspects_nested_calls_signatures_and_return_types() {
    let source = r#"programa {
  inclua biblioteca Matematica --> m
  funcao inteiro dobro(inteiro n) {
    se (n > 0) {
      m.potencia(2, n)
    }
    retorne n
  }
  funcao inicio() {}
}"#;
    let program = parse(source).expect("valid program");
    let function = editor_line(&program, source, 3).expect("function");
    assert_eq!(function.construct, C::Function);
    assert_eq!(function.parameters[0].name, "n");
    assert_eq!(function.return_type.as_deref(), Some("inteiro"));
    let call = editor_line(&program, source, 5).unwrap().call.unwrap();
    assert_eq!(call.receiver.as_deref(), Some("m"));
    assert_eq!(call.library.as_deref(), Some("Matematica"));
    assert_eq!(call.arguments, ["2", "n"]);
    let returned = editor_line(&program, source, 7).unwrap();
    assert_eq!(returned.construct, C::Return);
    assert_eq!(returned.return_type.as_deref(), Some("inteiro"));
    assert!(editor_line(&program, source, 6).is_none());
}
