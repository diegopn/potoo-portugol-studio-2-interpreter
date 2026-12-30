use std::{
    fs,
    io::{self, BufRead, BufWriter, Write},
    process::ExitCode,
};

use potoo_portugol_interpreter::RuntimeIo;

struct ConsoleIo {
    output: BufWriter<io::Stdout>,
    error: Option<io::Error>,
}

impl ConsoleIo {
    fn new() -> Self {
        Self {
            output: BufWriter::new(io::stdout()),
            error: None,
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        self.output.flush()
    }
}

impl RuntimeIo for ConsoleIo {
    fn write(&mut self, text: &str) {
        if self.error.is_none() {
            self.error = self.output.write_all(text.as_bytes()).err();
        }
    }

    fn read_line(&mut self) -> Result<String, String> {
        self.flush().map_err(|error| error.to_string())?;
        read_console_line()
    }
}

fn read_console_line() -> Result<String, String> {
    let mut input = String::new();
    if io::stdin()
        .lock()
        .read_line(&mut input)
        .map_err(|error| error.to_string())?
        == 0
    {
        return Err("standard input is closed".to_owned());
    }
    Ok(input.trim_end_matches(['\r', '\n']).to_owned())
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os();
    let program = arguments.next().unwrap_or_default();
    let Some(source_path) = arguments.next() else {
        eprintln!(
            "Usage: {} <source-file>",
            std::path::Path::new(&program).display()
        );
        return ExitCode::FAILURE;
    };
    if arguments.next().is_some() {
        eprintln!(
            "Usage: {} <source-file>",
            std::path::Path::new(&program).display()
        );
        return ExitCode::FAILURE;
    }

    let source = match fs::read_to_string(&source_path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!(
                "cannot read {}: {error}",
                std::path::Path::new(&source_path).display()
            );
            return ExitCode::FAILURE;
        }
    };

    let mut io = ConsoleIo::new();
    let result = potoo_portugol_interpreter::execute(&source, &mut io);
    if let Err(error) = io.flush() {
        eprintln!("output failed: {error}");
        return ExitCode::FAILURE;
    }

    match result {
        Ok(_) => ExitCode::SUCCESS,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                eprintln!("{diagnostic}");
            }
            ExitCode::FAILURE
        }
    }
}
