use potoo_portugol_interpreter::editor_output_line_break;

#[test]
fn identifies_native_output_commands() {
    assert_eq!(editor_output_line_break("escreva"), Some(false));
    assert_eq!(editor_output_line_break("ESCREVA"), None);
    assert_eq!(editor_output_line_break("escreval"), None);
}
