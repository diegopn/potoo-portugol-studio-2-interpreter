use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn send_http_request(
        &mut self,
        method: &str,
        url: &str,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
        timeout_millis: u64,
        expression: &Expression,
    ) -> Result<crate::HttpResponse, Diagnostic> {
        if body.len() > MAX_HTTP_RESPONSE_BYTES {
            return Err(runtime_error(
                expression,
                "o corpo da requisição excede 10 MiB",
            ));
        }
        let response = self.io.portugol_http_request(HttpRequest {
            method: method.to_owned(),
            url: url.to_owned(),
            headers,
            body,
            timeout_millis,
        });
        if self.io.should_stop() {
            self.stopped = true;
            return Err(runtime_error(expression, "execução interrompida"));
        }
        let response = response.map_err(|message| runtime_error(expression, message))?;
        if response.body.len() > MAX_HTTP_RESPONSE_BYTES {
            return Err(runtime_error(expression, "a resposta HTTP excede 10 MiB"));
        }
        Ok(response)
    }

    pub(in crate::interpreter) fn next_random(&mut self, bits: u32) -> u32 {
        self.random_state = self
            .random_state
            .wrapping_mul(0x5DEECE66D)
            .wrapping_add(0xB)
            & ((1_u64 << 48) - 1);
        (self.random_state >> (48 - bits)) as u32
    }

    pub(in crate::interpreter) fn next_random_bounded(&mut self, bound: i32) -> i32 {
        if (bound as u32).is_power_of_two() {
            return ((i64::from(bound) * i64::from(self.next_random(31))) >> 31) as i32;
        }
        loop {
            let bits = self.next_random(31) as i32;
            let value = bits % bound;
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }

    pub(in crate::interpreter) fn tick(
        &mut self,
        line: usize,
        column: usize,
    ) -> Result<(), Diagnostic> {
        if self.io.should_stop() {
            self.stopped = true;
            return Ok(());
        }
        self.steps = self.steps.saturating_add(1);
        if self.steps > self.step_limit {
            Err(Diagnostic::new(
                DiagnosticKind::Runtime,
                "limite de instruções excedido; a execução foi interrompida",
                line,
                column,
            ))
        } else {
            Ok(())
        }
    }

    pub(in crate::interpreter) fn write_output(
        &mut self,
        units: &[u16],
        expression: &Expression,
    ) -> Result<(), Diagnostic> {
        let next_size = self
            .output_bytes
            .checked_add(crate::utf16_byte_len(units))
            .ok_or_else(|| runtime_error(expression, "limite de saída do programa excedido"))?;
        if next_size > self.output_limit {
            return Err(runtime_error(
                expression,
                format!(
                    "limite de saída do programa excedido ({} bytes)",
                    self.output_limit
                ),
            ));
        }
        self.output_bytes = next_size;
        self.io.write_utf16(units);
        Ok(())
    }

    pub(in crate::interpreter) fn validate_string_size(
        &self,
        value: &Value,
        expression: &Expression,
    ) -> Result<(), Diagnostic> {
        let size = match value {
            Value::String(text) => text.len(),
            Value::Utf16String(units) => crate::utf16_byte_len(units),
            _ => 0,
        };
        if size > self.string_limit {
            return Err(runtime_error(
                expression,
                format!("texto excede o limite de {} bytes", self.string_limit),
            ));
        }
        Ok(())
    }
}
