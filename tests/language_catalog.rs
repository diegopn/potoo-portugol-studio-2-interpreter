use potoo_portugol_interpreter::{BUILTIN_FUNCTIONS, ENTRY_POINT, LANGUAGE_KEYWORDS, check, parse};

#[test]
fn catalog_matches_reserved_words_and_global_functions() {
    assert_eq!(ENTRY_POINT, "inicio");
    assert!(LANGUAGE_KEYWORDS.contains(&ENTRY_POINT));
    for word in LANGUAGE_KEYWORDS {
        if *word == ENTRY_POINT {
            continue;
        }
        let source = format!("programa {{ inteiro {word} }}");
        assert!(parse(&source).is_err(), "{word} must be reserved");
    }
    for name in BUILTIN_FUNCTIONS {
        let source = format!("programa {{ funcao inicio() {{ inteiro {name} }} }}");
        let program = parse(&source).expect("function name is lexically an identifier");
        assert!(check(&program).is_err(), "{name} must not be redeclared");
    }
}

#[test]
fn catalog_includes_all_global_calls() {
    for call in ["leia(x)", "escreva(x)", "limpa()", "sorteia(1, 2)"] {
        let name = call.split('(').next().unwrap();
        assert!(BUILTIN_FUNCTIONS.contains(&name));
        let source = format!("programa {{ funcao inicio() {{ inteiro x = 1 {call} }} }}");
        let program = parse(&source).expect("valid source");
        check(&program).expect("valid global call");
    }
}
