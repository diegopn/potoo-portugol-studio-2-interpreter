use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_graphics_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = if name == "obter_RGB" {
            "obter_rgb"
        } else {
            name
        };
        let (arity, returns_integer) = match name {
            "iniciar_modo_grafico" => (1, false),
            "fechar_janela" => (0, false),
            "minimizar_janela" => (0, false),
            "restaurar_janela" => (0, false),
            "ocultar_borda_janela" => (0, false),
            "exibir_borda_janela" => (0, false),
            "encerrar_modo_grafico" => (0, false),
            "definir_dimensoes_janela" => (2, false),
            "definir_titulo_janela" => (1, false),
            "limpar" => (0, false),
            "renderizar" => (0, false),
            "renderizar_imagem" => (2, true),
            "desenhar_retangulo" => (6, false),
            "desenhar_poligono" => (2, false),
            "desenhar_elipse" => (5, false),
            "desenhar_ponto" => (2, false),
            "desenhar_linha" => (4, false),
            "carregar_imagem" => (1, true),
            "proximo_frame_gif" => (1, false),
            "transformar_imagem" => (5, true),
            "redimensionar_imagem" => (4, true),
            "obter_cor_pixel" => (3, true),
            "obter_RGB" => (2, true),
            "transformar_porcao_imagem" => (9, true),
            "desenhar_imagem" => (3, false),
            "salvar_imagem" => (2, false),
            "desenhar_quadro_atual_gif" => (3, false),
            "desenhar_porcao_imagem" => (7, false),
            "obter_intervalo_gif" => (1, true),
            "obter_numero_quadros_gif" => (1, true),
            "obter_numero_quadro_atual_gif" => (1, true),
            "obter_quadro_gif" => (2, true),
            "definir_quadro_gif" => (2, false),
            "liberar_imagem" => (1, false),
            "desenhar_texto" => (3, false),
            "definir_cor" => (1, false),
            "definir_gradiente" => (3, false),
            "definir_fonte_texto" => (1, false),
            "definir_tamanho_texto" => (1, false),
            "definir_estilo_texto" => (3, false),
            "largura_texto" => (1, true),
            "altura_texto" => (1, true),
            "largura_imagem" => (1, true),
            "altura_imagem" => (1, true),
            "criar_cor" => (3, true),
            "carregar_fonte" => (1, false),
            "definir_icone_janela" => (1, false),
            "definir_opacidade" => (1, false),
            "definir_rotacao" => (1, false),
            "largura_janela" => (0, true),
            "altura_janela" => (0, true),
            "largura_tela" => (0, true),
            "altura_tela" => (0, true),
            "entrar_modo_tela_cheia" => (0, false),
            "sair_modo_tela_cheia" => (0, false),
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'Graficos.{name}' espera {arity} argumento(s)"),
            ));
        }
        let host_arguments = arguments
            .iter()
            .map(|value| Self::value_to_host(value, expression, 0))
            .collect::<Result<Vec<_>, _>>()?;
        let result = self
            .io
            .portugol_graphics_utf16(&function_name, &host_arguments)
            .map_err(|message| runtime_error(expression, message))?;
        let value = match (returns_integer, result) {
            (true, HostValue::Integer(value)) => Value::Integer(value as i32 as i64),
            (false, HostValue::Null) => Value::Null,
            (true, _) => {
                return Err(runtime_error(
                    expression,
                    format!("a função 'Graficos.{name}' não retornou um inteiro"),
                ));
            }
            (false, _) => {
                return Err(runtime_error(
                    expression,
                    format!("a função 'Graficos.{name}' não retornou vazio"),
                ));
            }
        };
        Ok(Some(value))
    }
}
