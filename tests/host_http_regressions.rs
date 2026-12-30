use potoo_portugol_interpreter::{HttpRequest, HttpResponse, RuntimeIo, execute};

#[derive(Default)]
struct HttpHost {
    output: String,
    cancelled: bool,
    cancel_during_request: bool,
    complete_after_cancel: bool,
    response_size: usize,
}

impl RuntimeIo for HttpHost {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn read_line(&mut self) -> Result<String, String> {
        Err("entrada indisponível".to_owned())
    }

    fn should_stop(&mut self) -> bool {
        self.cancelled
    }

    fn portugol_http_request(&mut self, _: HttpRequest) -> Result<HttpResponse, String> {
        self.cancelled = self.cancel_during_request;
        if self.cancelled && !self.complete_after_cancel {
            return Err("requisição cancelada".to_owned());
        }
        Ok(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: vec![b'x'; self.response_size],
        })
    }
}

#[test]
fn cancelling_an_address_check_does_not_write_its_fallback_value() {
    let source = r#"programa {
        inclua biblioteca Internet
        funcao inicio() {
            escreva(Internet.endereco_disponivel("http://localhost/"))
        }
    }"#;
    for complete_after_cancel in [false, true] {
        let mut host = HttpHost {
            cancel_during_request: true,
            complete_after_cancel,
            ..HttpHost::default()
        };
        execute(source, &mut host).expect("cancellation should stop successfully");
        assert!(host.output.is_empty(), "{:?}", host.output);
    }
}

#[test]
fn rejects_http_responses_over_the_body_limit() {
    let source = r#"programa {
        inclua biblioteca Internet
        funcao inicio() {
            escreva(Internet.obter_texto("http://localhost/"))
        }
    }"#;
    let mut host = HttpHost {
        response_size: 10 * 1024 * 1024 + 1,
        ..HttpHost::default()
    };
    let errors = execute(source, &mut host).expect_err("oversized responses should fail");
    assert!(errors[0].message.contains("10 MiB"));
    assert!(host.output.is_empty());
}
