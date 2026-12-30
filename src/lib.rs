//! Reusable Portugol language engine for the Potoo IDE and other Rust apps.

mod constant_indices;
pub use constant_indices::{ConstantIndexViolation, constant_index_violations};
mod constant_conditions;
pub use constant_conditions::{ConstantCondition, constant_conditions};
mod editor_imports;
pub use editor_imports::{EditorLibraryContext, editor_library_context, editor_library_members};
mod editor_line;
pub use editor_line::{
    EditorCall, EditorConstruct, EditorDimension, EditorLineAnalysis, EditorSymbol, editor_line,
};
mod editor_tokens;
pub use editor_tokens::{EditorToken, EditorTokenKind, editor_tokens};
mod editor_expression;
pub use editor_expression::{EditorExpression, editor_expression};
/// Canonical spelling of the assignment operator for source presentation.
pub const ASSIGNMENT_OPERATOR: &str = "=";

pub mod ast;
mod call_arguments;
pub mod catalog;
mod graphics_constants;
mod interpreter;
mod keyboard;
mod language_info;
mod lexer;
mod objects;
mod parser;
mod semantic;
mod statement_range;

pub use call_arguments::call_arguments;
pub use statement_range::{recoverable_statement_range, statement_range};

pub use language_info::{BUILTIN_FUNCTIONS, ENTRY_POINT, LANGUAGE_KEYWORDS};

use std::fmt;
use std::time::Duration;

// Count UTF-8 bytes, using the replacement character's size for isolated units.
pub(crate) fn utf16_byte_len(units: &[u16]) -> usize {
    char::decode_utf16(units.iter().copied())
        .map(|character| character.unwrap_or(char::REPLACEMENT_CHARACTER).len_utf8())
        .sum()
}

pub(crate) fn utf16_json_text(units: &[u16]) -> String {
    let mut text = String::new();
    for character in char::decode_utf16(units.iter().copied()) {
        match character {
            Ok(character) => text.push(character),
            Err(error) => text.push_str(&format!("\\u{:04x}", error.unpaired_surrogate())),
        }
    }
    text
}

/// Kind of problem reported while analyzing or executing a Portugol program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticKind {
    Lexical,
    Syntax,
    Type,
    Runtime,
}

/// Source location for an error reported by the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub message: String,
    pub line: usize,
    pub column: usize,
}

/// One-based location of a currently executing statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceLocation {
    pub line: usize,
    pub column: usize,
}

/// A visible variable value reported to a debugger host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariableSnapshot {
    pub name: String,
    pub value: String,
}

/// Values visible at a statement boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionPoint {
    pub location: SourceLocation,
    pub variables: Vec<VariableSnapshot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlAction {
    Continue,
    Step,
    Stop,
}

/// Local date and time supplied by the runtime host for the `Calendario` library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// Sunday is 1, matching the `Calendario` library in Portugol Studio 2.0.
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millisecond: u32,
}

/// An HTTP request delegated by a standard library function to the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub timeout_millis: u64,
}

/// The status, headers, and bounded response body returned by the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// A scalar or array value passed between a language library and its host.
#[derive(Clone, Debug, PartialEq)]
pub enum HostValue {
    Null,
    Integer(i64),
    Real(f64),
    Logical(bool),
    Character(char),
    String(String),
    Array(Vec<HostValue>),
}

/// A host argument that can also carry isolated UTF-16 units.
#[derive(Clone, Debug, PartialEq)]
pub enum Utf16HostValue {
    /// A value already supported by the existing host interface.
    Value(HostValue),
    Character(u16),
    String(Vec<u16>),
    Array(Vec<Utf16HostValue>),
}

impl Utf16HostValue {
    fn to_host_value(&self) -> Result<HostValue, String> {
        match self {
            Self::Value(value) => Ok(value.clone()),
            Self::Character(unit) => char::from_u32(u32::from(*unit))
                .map(HostValue::Character)
                .ok_or_else(|| "o host não aceita unidades UTF-16 isoladas".to_owned()),
            Self::String(units) => String::from_utf16(units)
                .map(HostValue::String)
                .map_err(|_| "o host não aceita unidades UTF-16 isoladas".to_owned()),
            Self::Array(values) => values
                .iter()
                .map(Self::to_host_value)
                .collect::<Result<Vec<_>, _>>()
                .map(HostValue::Array),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAccessMode {
    Read,
    Write,
    Append,
}

impl Diagnostic {
    fn new(kind: DiagnosticKind, message: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            kind,
            message: message.into(),
            line,
            column,
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for Diagnostic {}

/// Host-provided input and output for an executing program.
pub trait RuntimeIo {
    fn write(&mut self, text: &str);

    /// Writes UTF-16 units. The default replaces isolated surrogates with U+FFFD.
    fn write_utf16(&mut self, units: &[u16]) {
        self.write(&String::from_utf16_lossy(units));
    }
    fn read_line(&mut self) -> Result<String, String>;

    /// Reads UTF-16 units. Hosts can override this to preserve isolated surrogates.
    fn read_line_utf16(&mut self) -> Result<Vec<u16>, String> {
        self.read_line().map(|text| text.encode_utf16().collect())
    }

    /// Clears the host output area when the program calls `limpa()`.
    fn clear_output(&mut self) {}

    /// Checked before statements and on loop iterations, including without I/O.
    /// A requested stop ends execution successfully.
    fn should_stop(&mut self) -> bool {
        false
    }

    /// Waits for a requested duration. Hosts can override this to make waits interruptible.
    fn wait(&mut self, duration: Duration) -> Result<(), String> {
        std::thread::sleep(duration);
        Ok(())
    }

    /// Returns local wall-clock fields for the `Calendario` library.
    fn calendar_now(&mut self) -> Result<CalendarDateTime, String> {
        Err("o host não fornece data e hora locais".to_owned())
    }

    /// Opens a project file for the `Arquivos` library and returns its opaque handle.
    fn portugol_file_open(&mut self, _path: &str, _mode: FileAccessMode) -> Result<i64, String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    fn portugol_file_close(&mut self, _handle: i64) -> Result<(), String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    fn portugol_file_is_eof(&mut self, _handle: i64) -> Result<bool, String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    fn portugol_file_read_line(&mut self, _handle: i64) -> Result<String, String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    /// Reads a file line as UTF-16 units. Hosts may preserve isolated surrogates.
    fn portugol_file_read_line_utf16(&mut self, handle: i64) -> Result<Vec<u16>, String> {
        self.portugol_file_read_line(handle)
            .map(|line| line.encode_utf16().collect())
    }

    /// Writes a file line as UTF-16 units. The default requires valid Unicode.
    fn portugol_file_write_line_utf16(&mut self, handle: i64, line: &[u16]) -> Result<(), String> {
        let line = String::from_utf16(line)
            .map_err(|_| "o host não aceita unidades UTF-16 isoladas".to_owned())?;
        self.portugol_file_write_line(handle, &line)
    }

    fn portugol_file_write_line(&mut self, _handle: i64, _line: &str) -> Result<(), String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    /// Replaces text using Portugol Studio 2.0 regular-expression search and replacement syntax.
    fn portugol_file_replace_text(
        &mut self,
        _path: &str,
        _search: &str,
        _replacement: &str,
        _only_first: bool,
    ) -> Result<(), String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    /// Sends an HTTP request for the `Internet` and `ServicosWeb` libraries.
    fn portugol_http_request(&mut self, _request: HttpRequest) -> Result<HttpResponse, String> {
        Err("o host não oferece suporte às bibliotecas Internet e ServicosWeb".to_owned())
    }

    /// Writes downloaded data to a project-relative path for `Internet.baixar_imagem`.
    fn portugol_file_write_bytes(&mut self, _path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err("o host não oferece suporte ao download de arquivos".to_owned())
    }

    /// Decodes and saves an image in the requested format for `Internet.baixar_imagem`.
    fn portugol_file_write_image(
        &mut self,
        _path: &str,
        _bytes: &[u8],
        _format: &str,
    ) -> Result<(), String> {
        Err("o host não oferece suporte ao download de imagens".to_owned())
    }

    /// Tests a Java-compatible key code while a Portugol graphics window is focused.
    fn portugol_key_pressed(&mut self, _key: i64) -> Result<bool, String> {
        Err("o host não oferece suporte à biblioteca Teclado".to_owned())
    }

    /// Returns whether any key is held while a Portugol graphics window is focused.
    fn portugol_any_key_pressed(&mut self) -> Result<bool, String> {
        Err("o host não oferece suporte à biblioteca Teclado".to_owned())
    }

    /// Waits for a key press in the Portugol graphics window and returns its Java-compatible code.
    fn portugol_read_key(&mut self) -> Result<i64, String> {
        Err("o host não oferece suporte à biblioteca Teclado".to_owned())
    }

    /// Tests a Portugol mouse button (`0` left, `1` right, `2` middle).
    fn portugol_mouse_button_pressed(&mut self, _button: i64) -> Result<bool, String> {
        Err("o host não oferece suporte à biblioteca Mouse".to_owned())
    }

    /// Returns whether any mouse button is held in the Portugol graphics window.
    fn portugol_any_mouse_button_pressed(&mut self) -> Result<bool, String> {
        Err("o host não oferece suporte à biblioteca Mouse".to_owned())
    }

    /// Waits for a mouse click in the Portugol graphics window and returns its button code.
    fn portugol_read_mouse_button(&mut self) -> Result<i64, String> {
        Err("o host não oferece suporte à biblioteca Mouse".to_owned())
    }

    /// Returns the pointer coordinates relative to the Portugol graphics window.
    fn portugol_mouse_position(&mut self) -> Result<(i64, i64), String> {
        Err("o host não oferece suporte à biblioteca Mouse".to_owned())
    }

    /// Hides or shows the pointer over the Portugol graphics window.
    fn portugol_mouse_set_cursor_visible(&mut self, _visible: bool) -> Result<(), String> {
        Err("o host não oferece suporte à biblioteca Mouse".to_owned())
    }

    /// Runs a graphics operation with UTF-16 arguments. The default calls the existing host interface.
    fn portugol_graphics_utf16(
        &mut self,
        function: &str,
        arguments: &[Utf16HostValue],
    ) -> Result<HostValue, String> {
        let arguments = arguments
            .iter()
            .map(Utf16HostValue::to_host_value)
            .collect::<Result<Vec<_>, _>>()?;
        self.portugol_graphics(function, &arguments)
    }

    /// Runs an audio operation with UTF-16 arguments. The default calls the existing host interface.
    fn portugol_audio_utf16(
        &mut self,
        function: &str,
        arguments: &[Utf16HostValue],
    ) -> Result<HostValue, String> {
        let arguments = arguments
            .iter()
            .map(Utf16HostValue::to_host_value)
            .collect::<Result<Vec<_>, _>>()?;
        self.portugol_audio(function, &arguments)
    }

    /// Runs an operation from the `Graficos` library in the host's graphics window.
    fn portugol_graphics(
        &mut self,
        _function: &str,
        _arguments: &[HostValue],
    ) -> Result<HostValue, String> {
        Err("o host não oferece suporte à biblioteca Graficos".to_owned())
    }

    /// Runs an operation from the `Sons` library in the host's audio service.
    fn portugol_audio(
        &mut self,
        _function: &str,
        _arguments: &[HostValue],
    ) -> Result<HostValue, String> {
        Err("o host não oferece suporte à biblioteca Sons".to_owned())
    }

    fn portugol_file_exists(&mut self, _path: &str) -> Result<bool, String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    fn portugol_file_delete(&mut self, _path: &str) -> Result<(), String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    fn portugol_file_select(
        &mut self,
        _extensions: &[String],
        _allow_all_files: bool,
    ) -> Result<Option<String>, String> {
        Err("o host não oferece suporte à seleção de arquivos".to_owned())
    }

    fn portugol_list_directories(&mut self, _path: &str) -> Result<Vec<String>, String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    fn portugol_list_files(
        &mut self,
        _path: &str,
        _extensions: Option<&[String]>,
    ) -> Result<Vec<String>, String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    fn portugol_create_directory(&mut self, _path: &str) -> Result<(), String> {
        Err("o host não oferece suporte à biblioteca Arquivos".to_owned())
    }

    /// Enables statement callbacks when a host starts a debugging session.
    fn is_debugging(&self) -> bool {
        false
    }

    /// Called before a statement executes, with the variables visible at that point.
    /// Blocks are also statement boundaries. A stop ends execution successfully.
    fn on_statement(&mut self, _point: &ExecutionPoint) -> Result<ControlAction, String> {
        Ok(ControlAction::Continue)
    }
}

/// Limits the amount of work a single execution may perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecutionOptions {
    /// Maximum number of executed statements and loop iterations.
    pub max_steps: u64,
    /// Maximum total output sent to the host, in bytes.
    pub max_output_bytes: usize,
    /// Maximum size of one string value, in bytes.
    pub max_string_bytes: usize,
    /// Maximum number of allocated array elements per program.
    /// Also bounds retained object values and handles in a separate store.
    pub max_array_elements: usize,
    /// Maximum total time spent in `Util.aguarde` during one run, in milliseconds.
    pub max_wait_millis: u64,
}

impl Default for ExecutionOptions {
    fn default() -> Self {
        Self {
            max_steps: 1_000_000,
            max_output_bytes: 1024 * 1024,
            max_string_bytes: 1024 * 1024,
            max_array_elements: 100_000,
            max_wait_millis: 30_000,
        }
    }
}

/// Parses and executes one complete Portugol source file.
pub fn execute(source: &str, io: &mut dyn RuntimeIo) -> Result<(), Vec<Diagnostic>> {
    execute_with_options(source, io, ExecutionOptions::default())
}

/// Parses one complete Portugol source file into its syntax tree without executing it.
pub fn parse(source: &str) -> Result<ast::Program, Vec<Diagnostic>> {
    let tokens = lexer::scan(source)?;
    parser::Parser::new(tokens).parse()
}

/// Completes only the program, entry function and conditionals at EOF for debugger recovery.
/// Open loops and other functions are rejected. The result is parsed strictly before return.
pub fn complete_debug_prefix(source: &str) -> Option<String> {
    parser::Parser::complete_debug_prefix(source)
}

/// Checks a parsed program using the same semantic rules as execution.
pub fn check(program: &ast::Program) -> Result<(), Vec<Diagnostic>> {
    semantic::analyze(program)
}

/// Parses and executes a source file with explicit execution limits.
pub fn execute_with_options(
    source: &str,
    io: &mut dyn RuntimeIo,
    options: ExecutionOptions,
) -> Result<(), Vec<Diagnostic>> {
    let program = parse(source)?;
    check(&program)?;
    interpreter::Interpreter::new(program, io, options).execute()
}

mod editor;

pub use editor::{SourceRegion, SourceRegionKind};

/// Returns literal and comment ranges from the native lexer, including
/// unfinished regions. Returns None when cancelled.
pub fn editor_regions(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<SourceRegion>> {
    lexer::editor_regions(source, cancelled)
}

/// Whether a block comment beginning on this line is unterminated.
pub fn editor_unclosed_block_comment_on_line(source: &str, line: usize) -> bool {
    if line == 0 {
        return false;
    }
    let Some(regions) = editor_regions(source, &|| false) else {
        return false;
    };
    let characters: Vec<_> = source.chars().collect();
    let start: usize = source
        .split_inclusive('\n')
        .take(line - 1)
        .map(|part| part.chars().count())
        .sum();
    let end = source
        .split_inclusive('\n')
        .take(line)
        .map(|part| part.chars().count())
        .sum();
    regions.into_iter().any(|region| {
        region.kind == SourceRegionKind::Comment
            && !region.closed
            && (start..end).contains(&region.range.start)
            && characters.get(region.range.start..region.range.start + 2) == Some(&['/', '*'][..])
    })
}

mod editor_identifiers;
pub use editor_identifiers::editor_declared_identifiers;

/// Whether this built-in output command appends a line break.
pub fn editor_output_line_break(name: &str) -> Option<bool> {
    (name == language_info::WRITE_NAME).then_some(false)
}
