//! Words and global functions recognized by the language.

/// The function called when a program starts.
pub const ENTRY_POINT: &str = "inicio";

macro_rules! reserved_words {
    ($($word:literal),+ $(,)?) => {
        /// Reserved words, including the contextual entry point used for highlighting.
        pub const LANGUAGE_KEYWORDS: &[&str] = &[$($word),+, ENTRY_POINT];

        pub(crate) fn is_reserved_word(name: &str) -> bool {
            matches!(name, $($word)|+)
        }
    };
}

reserved_words![
    "real",
    "inteiro",
    "vazio",
    "logico",
    "cadeia",
    "caracter",
    "faca",
    "enquanto",
    "para",
    "se",
    "senao",
    "const",
    "funcao",
    "programa",
    "escolha",
    "caso",
    "contrario",
    "pare",
    "retorne",
    "inclua",
    "biblioteca",
    "nao",
    "e",
    "ou",
    "verdadeiro",
    "falso",
];

pub(crate) const WRITE_NAME: &str = "escreva";

/// Global functions available without importing a library.
pub const BUILTIN_FUNCTIONS: &[&str] = &["leia", WRITE_NAME, "limpa", "sorteia"];

pub(crate) fn is_builtin_function(name: &str) -> bool {
    BUILTIN_FUNCTIONS.contains(&name)
}
