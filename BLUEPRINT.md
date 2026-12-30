# Portugol Studio 2.0 — Architecture Blueprint

## Purpose and scope

Implements Portugol Studio 2 parsing and semantic checks, then executes with a large host-service surface for graphics, files, audio, input, calendar and web operations. This document describes the current local implementation and the boundaries future changes should preserve. The interpreter remains an independent Rust crate; IDE adapters and cross-interpreter orchestration belong outside this repository.

- Package: `potoo-portugol-interpreter` `0.4.0`
- License: `GPL-3.0-or-later`
- Repository: https://github.com/diegopn/potoo-portugol-studio-2-interpreter
- Executable target(s):
- `potoo-portugol-studio-2`

## Runtime lifecycle

```text
source → lexer/parser → AST → semantic analysis → execution state/limits → built-ins and host services
```

The command-line binary is an adapter: it parses arguments, reads source and options, constructs or selects the host, invokes the library API, and maps diagnostics or runtime failures to process output and exit status. Keep language semantics in the library rather than duplicating them in the CLI.

## Architectural boundaries

- **Syntax:** owns source text scanning, tokens, spans, grammar rules and AST construction. Parser diagnostics should retain source locations.
- **Analysis:** where present, validates names, types, declarations, purity, profiles or other static constraints before execution. It should not perform runtime I/O.
- **Runtime:** owns interpreter state, evaluation order, scope/storage, control flow and built-in dispatch. Keep host effects behind the existing host or I/O interfaces.
- **Language model:** AST, runtime values, types, diagnostics, source locations and domain state are the contracts between phases.
- **CLI:** owns filesystem/terminal integration, argument parsing and process exit behavior. It should call the public library API.

## Source map

The paths below are the current Rust source inventory. Responsibility is grouped by directory and should follow the module name; update this map when modules move or new execution phases are introduced.

- `src/ast.rs`
- `src/bin/potoo-portugol-studio-2.rs`
- `src/graphics_constants.rs`
- `src/interpreter/builtins/math.rs`
- `src/interpreter/builtins/mod.rs`
- `src/interpreter/builtins/text.rs`
- `src/interpreter/builtins/types.rs`
- `src/interpreter/execution/core.rs`
- `src/interpreter/execution/evaluation.rs`
- `src/interpreter/execution/functions.rs`
- `src/interpreter/execution/host_services/audio.rs`
- `src/interpreter/execution/host_services/calendar.rs`
- `src/interpreter/execution/host_services/common.rs`
- `src/interpreter/execution/host_services/files.rs`
- `src/interpreter/execution/host_services/graphics.rs`
- `src/interpreter/execution/host_services/internet.rs`
- `src/interpreter/execution/host_services/keyboard.rs`
- `src/interpreter/execution/host_services/mod.rs`
- `src/interpreter/execution/host_services/mouse.rs`
- `src/interpreter/execution/host_services/objects.rs`
- `src/interpreter/execution/host_services/utility.rs`
- `src/interpreter/execution/host_services/web_services.rs`
- `src/interpreter/execution/limits.rs`
- `src/interpreter/execution/mod.rs`
- `src/interpreter/execution/targets.rs`
- `src/interpreter/execution/variables.rs`
- `src/interpreter/locations.rs`
- `src/interpreter/mod.rs`
- `src/interpreter/numbers.rs`
- `src/interpreter/state.rs`
- `src/interpreter/values.rs`
- `src/keyboard.rs`
- `src/lexer.rs`
- `src/lib.rs`
- `src/objects.rs`
- `src/objects/json.rs`
- `src/objects/xml.rs`
- `src/parser.rs`
- `src/parser/declarations.rs`
- `src/parser/expressions.rs`
- `src/parser/statements.rs`
- `src/semantic/builtins.rs`
- `src/semantic/calls.rs`
- `src/semantic/expressions.rs`
- `src/semantic/helpers.rs`
- `src/semantic/mod.rs`
- `src/semantic/operators.rs`
- `src/semantic/state.rs`
- `src/semantic/statements.rs`
- `src/semantic/types.rs`

## Public API and host boundary

The library surface and its host traits are defined in `src/lib.rs` and the modules it re-exports. Prefer the existing parse/check/execute entry points and host abstractions when embedding the interpreter. Host implementations may provide input, output, files, graphics, time, randomness, modules or other services only where the current API exposes them. Avoid global process state and keep host effects observable and testable.

The runtime checks `should_stop` at statement and loop boundaries. Debug callbacks precede statement execution and expose the current scope. A stop inside a function call unwinds the surrounding expression without evaluating its remaining effects; execution ends successfully. Graphics arguments retain their numeric host types for validation by the host.

## UTF-16 source literals

The lexer preserves isolated UTF-16 units in Unicode escapes such as \uD800. Valid pairs become ordinary text, while isolated units use the existing UTF-16 runtime values. Character escapes can also carry a single isolated unit. Malformed hexadecimal escapes remain lexical errors. The official lexer permits four-digit Unicode escapes. Runtime behavior for isolated source escapes has not been independently confirmed against the original environment.

## Diagnostics and failure behavior

- Syntax and analysis errors should identify the relevant source span or location where the current model supports it.
- Runtime errors should preserve the interpreter's established diagnostic type and exit behavior.
- Do not silently convert a language error into successful output; keep CLI formatting separate from diagnostic construction.
- When changing evaluation order, scope rules, built-ins or host calls, add a focused regression test for the observable behavior.

## Tests and verification

The integration-test files currently present are:

- `tests/cli.rs`
- `tests/compatibility_regressions.rs`
- `tests/grammar_regressions.rs`
- `tests/language_features.rs`
- `tests/objects_keyboard_regressions.rs`
- `tests/program_execution.rs`
- `tests/semantic_regressions.rs`

Use unit tests for local helpers and integration tests for language-visible behavior. CLI tests should cover argument handling, input/output and exit codes. Conformance tests should capture documented language semantics; performance tests should measure behavior without fragile wall-clock assertions. Before merging a structural change, run `cargo fmt --all -- --check` and `cargo test --locked --offline` from this crate root.

## Extension and change guide

1. Add or change tokens and grammar in the syntax modules; keep AST construction and source spans consistent.
2. Add static rules to the analysis phase when they can be checked without executing the program.
3. Add runtime semantics in the narrowest existing evaluator, statement, call or built-in module.
4. Add host capabilities only through the existing trait/interface; keep the CLI as one concrete adapter.
5. Add tests for the new syntax, semantic rule, runtime result, diagnostics and host effects as applicable.
6. Update the README's supported-language claims and this blueprint when externally visible behavior or architecture changes.

## Invariants to preserve

- Preserve the language behavior already covered by the test suite, including evaluation order, scope, numeric rules, input/output and diagnostics.
- Keep parser, analyzer, runtime and CLI responsibilities distinct.
- Keep the crate independently buildable with its declared dependencies; do not add a dependency for work already handled by the standard library without measured need.
- Keep resource-heavy or nondeterministic host effects behind explicit interfaces and keep tests deterministic.

## Signed operands after binary operators

Potoo requires parentheses around a unary sign immediately following a binary expression operator. For example, use `3 + (-2)` in place of `3 + -2`. A sign at the start of an expression, including an assignment value or a function argument, remains valid where the language supports it. Languages without expression grouping can use a separate variable for the signed value.

This is a Potoo policy where the original reference permits the unparenthesized form. Each interpreter owns its validation and diagnostic.
