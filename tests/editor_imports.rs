use potoo_portugol_interpreter::{editor_library_context, editor_library_members};

#[test]
fn completes_only_native_include_names() {
    let source = "programa {\n // ação🙂\n inclua biblioteca Gra";
    let context = editor_library_context(source, source.chars().count()).unwrap();
    assert_eq!(context.prefix, "Gra");
    assert_eq!(context.start, source.chars().count() - 3);

    let empty = "programa {\n inclua biblioteca ";
    assert_eq!(
        editor_library_context(empty, empty.chars().count())
            .unwrap()
            .prefix,
        ""
    );
    for invalid in [
        "programa {\n // inclua biblioteca Gra",
        "programa {\n funcao inicio() { inclua biblioteca Gra",
        "programa {\n inclua biblioteca Graficos --> g",
        "programa {\n inclua biblioteca Graficos ",
        "programa {\n escreva(\"inclua biblioteca Gra",
    ] {
        assert!(
            editor_library_context(invalid, invalid.chars().count()).is_none(),
            "{invalid}"
        );
    }
}

#[test]
fn resolves_aliases_with_native_case_and_scope() {
    let source = "programa {\n inclua biblioteca Graficos-->g\n funcao inicio() { g. }\n}";
    let cursor = source.chars().count();
    assert!(editor_library_members(source, cursor, "g").contains(&"COR_VERDE"));
    assert!(editor_library_members(source, cursor, "G").is_empty());
    assert!(editor_library_members(source, cursor, "Graficos").contains(&"desenhar_poligono"));

    let commented = "programa {\n // inclua biblioteca Graficos --> g\n funcao inicio() {}\n}";
    assert!(editor_library_members(commented, commented.chars().count(), "g").is_empty());
}

#[test]
fn standalone_includes_support_completion_without_an_enclosing_program() {
    let source = "inclua biblioteca Matematica --> m\nm.po";
    assert!(editor_library_members(source, source.chars().count(), "m").contains(&"potencia"));
    let source = "// 🐦 é\ninclua biblioteca Mat";
    let context = editor_library_context(source, source.chars().count()).unwrap();
    assert_eq!(context.prefix, "Mat");
    assert_eq!(context.start, source.chars().count() - 3);
}

#[test]
fn resolves_each_include_without_consuming_following_directives() {
    let source = "programa {\n inclua biblioteca Matematica --> m\n inclua biblioteca Graficos --> g\n funcao inicio() { g. }\n}";
    let cursor = source.chars().count();
    assert!(editor_library_members(source, cursor, "m").contains(&"potencia"));
    assert!(editor_library_members(source, cursor, "g").contains(&"desenhar_poligono"));
}

#[test]
fn sources_without_includes_have_no_library_completion() {
    let source = "programa { funcao inicio() { escreva(\"ação🙂\") } }";
    for cursor in [0, 5, source.chars().count(), usize::MAX] {
        assert!(editor_library_context(source, cursor).is_none());
        assert!(editor_library_members(source, cursor, "Matematica").is_empty());
    }
}
