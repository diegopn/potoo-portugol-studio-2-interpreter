use potoo_portugol_interpreter::{HostValue, RuntimeIo, Utf16HostValue, execute};

#[derive(Default)]
struct Utf16Host {
    input: Vec<u16>,
    output: Vec<u16>,
    graphics: Vec<Utf16HostValue>,
}

impl RuntimeIo for Utf16Host {
    fn write(&mut self, _: &str) {
        panic!("the UTF-16 output callback should be used");
    }

    fn read_line(&mut self) -> Result<String, String> {
        Err("the UTF-16 input callback should be used".into())
    }

    fn read_line_utf16(&mut self) -> Result<Vec<u16>, String> {
        Ok(self.input.clone())
    }

    fn write_utf16(&mut self, units: &[u16]) {
        self.output.extend_from_slice(units);
    }

    fn portugol_graphics_utf16(
        &mut self,
        _: &str,
        arguments: &[Utf16HostValue],
    ) -> Result<HostValue, String> {
        self.graphics.extend_from_slice(arguments);
        Ok(HostValue::Null)
    }
}

#[test]
fn text_operations_preserve_and_recombine_surrogate_units() {
    let mut host = Utf16Host::default();
    execute(
        r#"programa {
  inclua biblioteca Texto --> t
  inclua biblioteca Tipos --> c
  inclua biblioteca Teclado
  funcao inicio() {
    caracter alto = t.obter_caracter("😀", 0)
    caracter baixo = t.obter_caracter("😀", 1)
    cadeia parte = t.extrair_subtexto("😀", 1, 2)
    escreva(c.caracter_para_cadeia(alto) + parte)
    escreva("|", t.numero_caracteres(parte), "|", t.posicao_texto(parte, "😀", 0))
    escreva("|", t.substituir("😀", "", "-"))
    cadeia isolado = c.caracter_para_cadeia(Teclado.caracter_tecla(55296))
    escreva("|", t.caixa_alta("a" + isolado + "b"), "|", c.cadeia_para_caracter(parte) == baixo)
  }
}"#,
        &mut host,
    )
    .unwrap();
    let mut expected = vec![0xD83D, 0xDE00];
    expected.extend("|1|1|".encode_utf16());
    expected.push(b'-' as u16);
    expected.extend([0xD83D, b'-' as u16, 0xDE00, b'-' as u16]);
    expected.extend("|A".encode_utf16());
    expected.push(0xD800);
    expected.extend("B|verdadeiro".encode_utf16());
    assert_eq!(host.output, expected);
}

#[test]
fn input_and_graphics_preserve_isolated_units() {
    let mut host = Utf16Host {
        input: vec![0xD800],
        ..Utf16Host::default()
    };
    execute(
        r#"programa {
  inclua biblioteca Graficos
  funcao inicio() {
    cadeia entrada
    leia(entrada)
    Graficos.desenhar_texto(1, 2, entrada)
    escreva(entrada)
  }
}"#,
        &mut host,
    )
    .unwrap();
    assert_eq!(host.output, [0xD800]);
    assert_eq!(host.graphics[2], Utf16HostValue::String(vec![0xD800]));
}

#[test]
fn object_keys_values_and_json_round_trip_isolated_units() {
    let mut host = Utf16Host::default();
    execute(
        r#"programa {
  inclua biblioteca Objetos
  inclua biblioteca Texto --> t
  funcao inicio() {
    cadeia chave = t.extrair_subtexto("😀", 0, 1)
    cadeia valor = t.extrair_subtexto("😀", 1, 2)
    inteiro o = Objetos.criar_objeto()
    Objetos.atribuir_propriedade(o, chave, valor)
    escreva(Objetos.obter_propriedade_tipo_cadeia(o, chave), "|")
    cadeia json = Objetos.obter_json(o)
    inteiro copia = Objetos.criar_objeto_via_json(json)
    escreva(Objetos.obter_propriedade_tipo_cadeia(copia, chave))
  }
}"#,
        &mut host,
    )
    .unwrap();
    assert_eq!(host.output, [0xDE00, b'|' as u16, 0xDE00]);
}

#[test]
fn source_literals_preserve_unpaired_utf16_units() {
    let mut host = Utf16Host::default();
    execute(
        r#"programa {
  inclua biblioteca Tipos --> tipos
  funcao inicio() {
    cadeia alto = "\uD800"
    cadeia baixo = "\uDC00"
    caracter c = '\uD800'
    escreva(alto, "|", baixo, "|", alto + baixo, "|", "\uD800A\uDC00")
    escreva("|", tipos.caracter_para_cadeia(c), "|", "\uD83D\uDE00", "\u0041")
  }
}"#,
        &mut host,
    )
    .unwrap();
    assert_eq!(
        host.output,
        [
            0xD800, 0x7C, 0xDC00, 0x7C, 0xD800, 0xDC00, 0x7C, 0xD800, 0x41, 0xDC00, 0x7C, 0xD800,
            0x7C, 0xD83D, 0xDE00, 0x41,
        ]
    );
}

#[test]
fn malformed_unicode_escape_still_reports_a_diagnostic() {
    let mut host = Utf16Host::default();
    let errors = execute(
        r#"programa { funcao inicio() { escreva("\uD80Z") } }"#,
        &mut host,
    )
    .unwrap_err();
    assert!(!errors.is_empty());
    assert!(host.output.is_empty());
}
