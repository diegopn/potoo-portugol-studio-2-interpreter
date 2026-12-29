use potoo_portugol_interpreter::{RuntimeIo, execute};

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

#[test]
fn real_text_matches_the_studio_java_8_distribution() {
    let cases = [
        ("0.0", "0.0"),
        ("-0.0", "-0.0"),
        ("0x1p-1074", "4.9E-324"),
        ("-0x1p-1074", "-4.9E-324"),
        ("0x1p-1073", "1.0E-323"),
        ("0x1p-1069", "1.58E-322"),
        ("0x1p-1022", "2.2250738585072014E-308"),
        ("0x1p-24", "5.9604644775390625E-8"),
        ("0x1p-25", "2.9802322387695312E-8"),
        ("0x1p55", "3.6028797018963968E16"),
        ("0x1p62", "4.6116860184273879E18"),
        ("-0x1.1d82c907da6fep84", "-2.1572592162149305E25"),
        ("1e-3", "0.001"),
        ("0.0009999999999999999", "9.999999999999998E-4"),
        ("9999999.999999998", "9999999.999999998"),
        ("1e7", "1.0E7"),
        ("1.7976931348623157e308", "1.7976931348623157E308"),
        ("NaN", "NaN"),
        ("Infinity", "Infinity"),
        ("-Infinity", "-Infinity"),
    ];
    for (input, expected) in cases {
        let source = format!(
            r#"programa {{
  inclua biblioteca Tipos
  funcao inicio() {{
    real valor = Tipos.cadeia_para_real("{input}")
    escreva(valor, "|", Tipos.real_para_cadeia(valor))
  }}
}}"#
        );
        let mut output = Output::default();
        execute(&source, &mut output).unwrap();
        assert_eq!(output.0, format!("{expected}|{expected}"), "{input}");
    }
}
