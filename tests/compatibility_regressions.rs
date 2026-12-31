use potoo_portugol_interpreter::{RuntimeIo, execute, parse};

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

fn run(source: &str) -> String {
    let mut io = Output::default();
    execute(source, &mut io).expect("program should execute");
    io.0
}

#[test]
fn function_lookup_uses_global_scope_not_the_callers_local_scope() {
    assert_eq!(
        run(r#"programa {
  inteiro x = 1
  funcao f() { escreva(x) }
  funcao g() { inteiro x = 2 f() }
  funcao inicio() { g() }
}"#),
        "1"
    );
}

#[test]
fn arrays_passed_by_value_share_the_reference_backing_array() {
    assert_eq!(
        run(r#"programa {
  funcao alterar(inteiro valores[]) { valores[0] = 9 }
  funcao inicio() {
    inteiro valores[1] = {1}
    alterar(valores)
    escreva(valores[0])
  }
}"#),
        "9"
    );
}

#[test]
fn integer_arithmetic_wraps_at_thirty_two_bits() {
    assert_eq!(
        run(r#"programa {
  funcao inicio() { escreva(2147483647 + 1) }
}"#),
        "-2147483648"
    );
}

#[test]
fn shift_count_uses_java_int_masking() {
    assert_eq!(
        run(r#"programa {
  funcao inicio() { escreva(1 << 32) }
}"#),
        "1"
    );
}

#[test]
fn multiplication_has_higher_precedence_than_division_in_the_reference() {
    assert_eq!(
        run(r#"programa {
  funcao inicio() { escreva(24 / 3 * 2) }
}"#),
        "4"
    );
}

#[test]
fn grammar_operator_alternatives_keep_their_reference_precedence() {
    assert_eq!(
        run(r#"programa {
  funcao inicio() {
    escreva(8 % 3 * 2, "|", 10 - 3 + 2, "|", 8 ^ 3 << 1, "|", 8 << 1 & 3)
  }
}"#),
        "2|5|22|0"
    );
}

#[test]
fn default_case_keeps_its_source_position_during_fallthrough() {
    assert_eq!(
        run(r#"programa {
  funcao inicio() {
    escolha (1) {
      caso 1: escreva("A")
      caso contrario: escreva("D")
      caso 2: escreva("B")
    }
  }
}"#),
        "ADB"
    );
}

#[test]
fn assignment_evaluates_an_index_once_before_its_value() {
    assert_eq!(
        run(r#"programa {
  inteiro chamadas = 0
  funcao inteiro indice() { chamadas++ retorne 0 }
  funcao inicio() {
    inteiro valores[1] = {0}
    valores[indice()] = 7
    escreva(chamadas, "|", valores[0])
  }
}"#),
        "1|7"
    );
}

#[test]
fn indexed_assignment_and_increment_evaluate_the_index_once_before_the_value() {
    assert_eq!(
        run(r#"programa {
  cadeia ordem = ""
  funcao inteiro indice() { ordem = ordem + "I" retorne 0 }
  funcao inteiro valor() { ordem = ordem + "V" retorne 7 }
  funcao inicio() {
    inteiro valores[1] = {30}
    valores[indice()] = valor()
    escreva(ordem, "|", valores[0], "|")
    inteiro cursor = 0
    escreva(valores[cursor++]++, "|", cursor, "|", valores[0], "|")
    cursor = 0
    escreva(++valores[cursor++], "|", cursor, "|", valores[0])
  }
}"#),
        "IV|7|7|1|8|9|1|9"
    );
}

#[test]
fn keyboard_character_conversion_preserves_a_lone_surrogate() {
    assert_eq!(
        run(r#"programa {
  inclua biblioteca Teclado
  inclua biblioteca Tipos
  funcao inicio() { escreva(Tipos.caracter_para_cadeia(Teclado.caracter_tecla(55296))) }
}"#),
        "�"
    );
}

#[test]
fn long_flat_expression_is_rejected_before_it_can_overflow_ast_drop() {
    let chain = vec!["1"; 1000].join("+");
    let source = format!("programa {{ funcao inicio() {{ escreva({chain}) }} }}");
    assert!(parse(&source).is_err());
}

#[test]
fn calendar_exports_all_reference_day_and_month_constants() {
    assert_eq!(
        run(r#"programa {
  inclua biblioteca Calendario --> c
  funcao inicio() {
    escreva(
      c.DIA_DOMINGO, c.DIA_SEGUNDA_FEIRA, c.DIA_TERCA_FEIRA,
      c.DIA_QUARTA_FEIRA, c.DIA_QUINTA_FEIRA, c.DIA_SEXTA_FEIRA, c.DIA_SABADO,
      c.MES_JANEIRO, c.MES_FEVEREIRO, c.MES_MARCO, c.MES_ABRIL, c.MES_MAIO,
      c.MES_JUNHO, c.MES_JULHO, c.MES_AGOSTO, c.MES_SETEMBRO, c.MES_OUTUBRO,
      c.MES_NOVEMBRO, c.MES_DEZEMBRO
    )
  }
}"#),
        "1234567123456789101112"
    );
}

#[test]
fn real_conversion_uses_java_format_parse_and_int_saturation() {
    assert_eq!(
        run(r#"programa {
  inclua biblioteca Tipos --> t
  funcao inicio() {
    escreva(
      t.real_para_cadeia(1.0), "|",
      t.real_para_cadeia(-0.0), "|",
      t.real_para_cadeia(0.0000001), "|",
      t.real_para_cadeia(t.cadeia_para_real(" 0x1.8p1 ")), "|",
      t.real_para_inteiro(3000000000.0)
    )
  }
}"#),
        "1.0|-0.0|1.0E-7|3.0|2147483647"
    );
}

#[test]
fn hexadecimal_real_parsing_saturates_extreme_binary_exponents() {
    assert_eq!(
        run(r#"programa {
  inclua biblioteca Tipos --> t
  funcao inicio() {
    escreva(
      t.real_para_cadeia(t.cadeia_para_real("0x1p999999999999999999")), "|",
      t.real_para_cadeia(t.cadeia_para_real("0x0p999999999999999999")), "|",
      t.real_para_cadeia(t.cadeia_para_real("0x1p-999999999999999999"))
    )
  }
}"#),
        "Infinity|0.0|0.0"
    );
}

#[test]
fn radix_conversion_removes_the_first_prefix_even_inside_the_text() {
    assert_eq!(
        run(r#"programa {
  inclua biblioteca Tipos --> t
  funcao inicio() {
    escreva(
      t.cadeia_para_inteiro("10xF", 16), "|",
      t.cadeia_para_inteiro("0x10X", 16), "|",
      t.cadeia_para_inteiro("0b10B", 2)
    )
  }
}"#),
        "31|1|1"
    );
}

#[test]
fn text_indices_lengths_and_search_positions_use_utf16_units() {
    assert_eq!(
        run(r#"programa {
  inclua biblioteca Texto --> t
  inclua biblioteca Tipos --> c
  funcao inicio() {
    escreva(
      t.numero_caracteres("😀"), "|",
      t.extrair_subtexto("😀", 0, 2), "|",
      t.posicao_texto("😀", "x😀", -4), "|",
      t.preencher_a_esquerda('0', -1, "a"), "|",
      c.cadeia_e_caracter("😀")
    )
  }
}"#),
        "2|😀|1|a|falso"
    );
}

#[test]
fn text_lowercase_and_logical_regex_match_reference_edge_cases() {
    assert_eq!(
        run(r#"programa {
  inclua biblioteca Texto --> t
  inclua biblioteca Tipos --> c
  funcao inicio() {
    escreva(t.caixa_baixa("ΟΣ ΟΣ.Α"), "|", c.cadeia_e_logico("verdadeirox"), "|", c.cadeia_e_logico("xfalso"))
  }
}"#),
        "ος οσ.α|verdadeiro|verdadeiro"
    );
}

#[test]
fn replacing_an_empty_target_inserts_between_utf16_units() {
    assert_eq!(
        run(r#"programa {
  inclua biblioteca Texto --> t
  funcao inicio() { escreva(t.substituir("abc", "", "-"), "|", t.substituir("", "", "-")) }
}"#),
        "-a-b-c-|-"
    );
}

#[test]
fn empty_target_replacement_splits_surrogate_pairs() {
    assert_eq!(
        run(r#"programa {
  inclua biblioteca Texto --> t
  funcao inicio() { escreva(t.substituir("😀", "", "-")) }
}"#),
        "-�-�-"
    );
}

#[test]
fn for_increment_does_not_initialize_before_the_first_iteration() {
    let source = r#"programa {
      funcao inicio() {
        inteiro x
        para (inteiro i = 0; i < 0; x = 1) { i++ }
        escreva(x)
      }
    }"#;
    let mut io = Output::default();
    assert!(execute(source, &mut io).is_err());
}

#[test]
fn math_preserves_nonfinite_comparisons_and_rounding_boundaries() {
    assert_eq!(
        run(r#"programa { inclua biblioteca Matematica
funcao inicio(){
  real n=Matematica.logaritmo(-1.0,2.0)
  escreva(n<0.0, n<=0.0, n>0.0, n>=0.0, "|", Matematica.arredondar(0.49999999999999994,0))
} }"#),
        "falsofalsofalsofalso|0.0"
    );
}

#[test]
fn object_nonfinite_reals_remain_real_until_serialized_and_reparsed() {
    for (expression, is_expected, text) in [
        ("Matematica.potencia(-1.0,0.5)", "lido!=lido", "NaN"),
        ("-Matematica.logaritmo(0.0,2.0)", "lido>1.0", "Infinity"),
        ("Matematica.logaritmo(0.0,2.0)", "lido< (-1.0)", "-Infinity"),
    ] {
        let source = format!(
            r#"programa {{ inclua biblioteca Objetos
inclua biblioteca Matematica
funcao inicio(){{
  inteiro o=Objetos.criar_objeto()
  Objetos.atribuir_propriedade(o,"n",{expression})
  real lido=Objetos.obter_propriedade_tipo_real(o,"n")
  cadeia json=Objetos.obter_json(o)
  inteiro copia=Objetos.criar_objeto_via_json(json)
  escreva({is_expected},"|",Objetos.tipo_propriedade(o,"n"),"|",json,"|",
          Objetos.tipo_propriedade(copia,"n"),"|",Objetos.obter_propriedade_tipo_cadeia(copia,"n"))
}} }}"#
        );
        assert_eq!(
            run(&source),
            format!("verdadeiro|4|{{\n  \"n\" : \"{text}\"\n}}|2|{text}")
        );
    }
}

#[test]
fn object_json_overflow_is_real_but_bare_nonfinite_tokens_are_invalid() {
    assert_eq!(
        run(r#"programa { inclua biblioteca Objetos
funcao inicio(){
  inteiro o=Objetos.criar_objeto_via_json("{\"mais\":1e400,\"menos\":-1e400,\"valores\":[1e400,-1e400]}")
  real mais=Objetos.obter_propriedade_tipo_real(o,"mais")
  real menos=Objetos.obter_propriedade_tipo_real_em_vetor(o,"valores",1)
  escreva(mais>1.0,"|",menos< (-1.0),"|",Objetos.obter_json(o))
} }"#),
        "verdadeiro|verdadeiro|{\n  \"mais\" : \"Infinity\",\n  \"menos\" : \"-Infinity\",\n  \"valores\" : [ \"Infinity\", \"-Infinity\" ]\n}"
    );
    for token in ["NaN", "Infinity", "-Infinity"] {
        let source = format!(
            r#"programa {{ inclua biblioteca Objetos
funcao inicio(){{
  inteiro o=Objetos.criar_objeto_via_json("{{\"n\":{token}}}")
  escreva(Objetos.contem_propriedade(o,"n"))
}} }}"#
        );
        assert_eq!(run(&source), "falso");
    }
}

#[test]
fn object_nonfinite_json_strings_are_not_read_as_reals() {
    let mut io = Output::default();
    let source = r#"programa { inclua biblioteca Objetos
funcao inicio(){
  inteiro o=Objetos.criar_objeto_via_json("{\"n\":\"NaN\"}")
  escreva(Objetos.obter_propriedade_tipo_real(o,"n"))
} }"#;
    assert!(execute(source, &mut io).is_err());
}

#[test]
fn text_search_skips_partial_surrogates_and_handles_repeated_prefixes() {
    assert_eq!(
        run(r#"programa {
      inclua biblioteca Texto --> t
      funcao inicio() {
        escreva(t.posicao_texto("😀", "😀😀", 1), "|",
                t.posicao_texto("", "😀", 1), "|",
                t.posicao_texto("aaaab", "aaaaaaaaaab", 0), "|",
                t.posicao_texto("a", "😀", 0))
      }
    }"#),
        "2|1|6|-1"
    );
}

#[test]
fn reference_and_value_overloads_preserve_argument_evaluation_order() {
    assert_eq!(
        run(r#"programa {
  funcao inteiro alterar(cadeia &texto) { texto = "novo" retorne 1 }
  funcao mostrar(inteiro &valor, inteiro n) { escreva(valor) }
  funcao mostrar(cadeia valor, inteiro n) { escreva(valor) }
  funcao inicio() {
    cadeia texto = "antigo"
    mostrar(texto, alterar(texto))
    escreva("|", texto)
  }
}"#),
        "antigo|novo"
    );
}
