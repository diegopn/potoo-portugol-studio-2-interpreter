use std::{
    fs,
    io::{Read, Write},
    process::{Command, Output, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

const CLI: &str = env!("CARGO_BIN_EXE_potoo-portugol-studio-2");

fn run(source: &str, input: &str) -> Output {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    let path = std::env::temp_dir().join(format!("potoo-portugol-studio-2-{process}-{unique}.por"));
    fs::write(&path, source).unwrap();

    let mut child = Command::new(CLI)
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    fs::remove_file(path).unwrap();
    output
}

#[test]
fn runs_a_simple_source_file() {
    let output = run(
        "programa { funcao inicio() { escreva(\"Olá, Portugol!\") } }",
        "",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "Olá, Portugol!");
}

#[test]
fn routes_terminal_input_and_output() {
    let output = run(
        "programa { funcao inicio() { inteiro valor escreva(\"Valor: \") leia(valor) escreva(valor) } }",
        "7\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "Valor: 7");
}

#[test]
fn flushes_prompt_before_waiting_for_terminal_input() {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    let path = std::env::temp_dir().join(format!("potoo-portugol-studio-2-{process}-{unique}.por"));
    fs::write(
        &path,
        "programa { funcao inicio() { inteiro valor escreva(\"Valor: \") leia(valor) escreva(valor) } }",
    )
    .unwrap();

    let mut child = Command::new(CLI)
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = child.stdout.take().unwrap();
    let (prompt_sender, prompt_receiver) = mpsc::channel();
    let (remaining_sender, remaining_receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut prompt = [0; 7];
        let prompt_result = output.read_exact(&mut prompt).map(|()| prompt);
        let _ = prompt_sender.send(prompt_result);

        let mut remaining = Vec::new();
        let remaining_result = output.read_to_end(&mut remaining).map(|_| remaining);
        let _ = remaining_sender.send(remaining_result);
    });

    let prompt = match prompt_receiver.recv_timeout(Duration::from_secs(2)) {
        Ok(Ok(prompt)) => prompt,
        Ok(Err(error)) => {
            let _ = child.kill();
            let _ = child.wait();
            fs::remove_file(path).unwrap();
            panic!("failed to read the terminal prompt: {error}");
        }
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            fs::remove_file(path).unwrap();
            panic!("the CLI did not flush its prompt before reading input: {error}");
        }
    };
    assert_eq!(&prompt, b"Valor: ");
    input.write_all(b"7\n").unwrap();
    drop(input);

    let status = child.wait().unwrap();
    let remaining = remaining_receiver
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap();
    fs::remove_file(path).unwrap();

    assert!(status.success());
    assert_eq!(remaining, b"7");
}

#[test]
fn reports_source_diagnostics_with_a_failure_status() {
    let output = run("@", "");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("1:1"));
}

#[test]
fn flushes_output_before_reporting_a_runtime_error() {
    let output = run(
        "programa { funcao inicio() { inteiro zero = 0 escreva(\"antes\") inteiro erro = 1 / zero } }",
        "",
    );

    assert!(!output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "antes");
    assert!(String::from_utf8_lossy(&output.stderr).contains("divisão por zero"));
}

#[test]
fn flushes_many_small_writes_on_exit() {
    let output = run(
        "programa { funcao inicio() { para (inteiro i = 0; i < 20000; i++) { escreva(\"x\") } } }",
        "",
    );

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, vec![b'x'; 20_000]);
}
