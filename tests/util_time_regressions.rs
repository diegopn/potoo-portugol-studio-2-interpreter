use potoo_portugol_interpreter::{RuntimeIo, execute};
use std::time::Duration;

#[derive(Default)]
struct DelayedInput(String);

impl RuntimeIo for DelayedInput {
    fn write(&mut self, text: &str) {
        self.0.push_str(text);
    }

    fn read_line(&mut self) -> Result<String, String> {
        std::thread::sleep(Duration::from_millis(100));
        Ok("entrada".to_owned())
    }
}

#[test]
fn elapsed_time_starts_before_the_first_util_call() {
    let source = r#"programa {
      inclua biblioteca Util --> u
      funcao inicio() {
        cadeia entrada
        inteiro valores[1]
        leia(entrada)
        u.numero_elementos(valores)
        escreva(u.tempo_decorrido(), "|")
        leia(entrada)
        escreva(u.tempo_decorrido())
      }
    }"#;
    let mut io = DelayedInput::default();
    execute(source, &mut io).unwrap();
    let (first, second) = io.0.split_once('|').unwrap();
    let first = first.parse::<i64>().unwrap();
    let second = second.parse::<i64>().unwrap();
    assert!(
        first >= 80,
        "time before the first Util call was {first} ms"
    );
    assert!(
        second - first >= 80,
        "time between calls was {} ms",
        second - first
    );
}
