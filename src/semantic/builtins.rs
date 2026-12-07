use super::*;

pub(super) fn builtin_argument_types(
    library: &str,
    function: &str,
) -> Option<&'static [BuiltinArgument]> {
    use BuiltinArgument as Arg;
    use Type as Ty;

    match library {
        "Matematica" => Some(match function {
            "arredondar" => &[Arg::Real, Arg::Integer],
            "potencia" | "raiz" | "logaritmo" | "maior_numero" | "menor_numero" => {
                &[Arg::Real, Arg::Real]
            }
            "seno" | "cosseno" | "tangente" | "valor_absoluto" => &[Arg::Real],
            _ => return None,
        }),
        "Texto" => Some(match function {
            "numero_caracteres" | "caixa_alta" | "caixa_baixa" => &[Arg::String],
            "posicao_texto" => &[Arg::String, Arg::String, Arg::Integer],
            "substituir" => &[Arg::String, Arg::String, Arg::String],
            "preencher_a_esquerda" => &[Arg::Character, Arg::Integer, Arg::String],
            "extrair_subtexto" => &[Arg::String, Arg::Integer, Arg::Integer],
            "obter_caracter" => &[Arg::String, Arg::Integer],
            _ => return None,
        }),
        "Tipos" => Some(match function {
            "cadeia_e_real"
            | "cadeia_e_logico"
            | "cadeia_e_caracter"
            | "cadeia_para_caracter"
            | "cadeia_para_real"
            | "cadeia_para_logico" => &[Arg::String],
            "cadeia_e_inteiro" | "cadeia_para_inteiro" => &[Arg::String, Arg::Integer],
            "inteiro_e_caracter"
            | "inteiro_para_caracter"
            | "inteiro_para_logico"
            | "inteiro_para_real" => &[Arg::Integer],
            "inteiro_para_cadeia" => &[Arg::Integer, Arg::Integer],
            "caracter_e_inteiro"
            | "caracter_e_logico"
            | "caracter_para_cadeia"
            | "caracter_para_inteiro"
            | "caracter_para_logico" => &[Arg::Character],
            "logico_para_cadeia" | "logico_para_inteiro" | "logico_para_caracter" => {
                &[Arg::Logical]
            }
            "real_para_cadeia" | "real_para_inteiro" => &[Arg::Real],
            _ => return None,
        }),
        "Util" => Some(match function {
            "numero_elementos" => &[Arg::Array(None, 1)],
            "numero_linhas" | "numero_colunas" => &[Arg::Array(None, 2)],
            "sorteia" => &[Arg::Integer, Arg::Integer],
            "aguarde" => &[Arg::Integer],
            "tempo_decorrido" | "obter_diretorio_usuario" => &[],
            _ => return None,
        }),
        "Calendario" => Some(match function {
            "dia_mes_atual" | "dia_semana_atual" | "mes_atual" | "ano_atual" | "minuto_atual"
            | "segundo_atual" | "milisegundo_atual" => &[],
            "hora_atual" => &[Arg::Logical],
            "dia_semana_completo" | "dia_semana_curto" | "dia_semana_abreviado" => {
                &[Arg::Integer, Arg::Logical, Arg::Logical]
            }
            _ => return None,
        }),
        "Arquivos" => Some(match function {
            "abrir_arquivo" => &[Arg::String, Arg::Integer],
            "escrever_linha" => &[Arg::String, Arg::Integer],
            "fechar_arquivo" | "fim_arquivo" | "ler_linha" => &[Arg::Integer],
            "substituir_texto" => &[Arg::String, Arg::String, Arg::String, Arg::Logical],
            "arquivo_existe" | "apagar_arquivo" | "criar_pasta" => &[Arg::String],
            "selecionar_arquivo" => &[Arg::Array(Some(Ty::String), 1), Arg::Logical],
            "listar_pastas" | "listar_arquivos" => {
                &[Arg::String, Arg::ArrayReference(Some(Ty::String), 1)]
            }
            "listar_arquivos_por_tipo" => &[
                Arg::String,
                Arg::ArrayReference(Some(Ty::String), 1),
                Arg::Array(Some(Ty::String), 1),
            ],
            _ => return None,
        }),
        "Objetos" => Some(match function {
            "criar_objeto" | "liberar" => &[],
            "criar_objeto_via_json" | "criar_objeto_via_xml" => &[Arg::String],
            "liberar_objeto" | "obter_json" => &[Arg::Integer],
            "atribuir_propriedade" => &[Arg::Integer, Arg::String, Arg::Any],
            "obter_propriedade_tipo_inteiro"
            | "obter_propriedade_tipo_real"
            | "obter_propriedade_tipo_logico"
            | "obter_propriedade_tipo_caracter"
            | "obter_propriedade_tipo_cadeia"
            | "obter_propriedade_tipo_objeto"
            | "obter_tamanho_vetor_propriedade"
            | "contem_propriedade"
            | "tipo_propriedade" => &[Arg::Integer, Arg::String],
            "obter_propriedade_tipo_objeto_em_vetor"
            | "obter_propriedade_tipo_caracter_em_vetor"
            | "obter_propriedade_tipo_logico_em_vetor"
            | "obter_propriedade_tipo_real_em_vetor"
            | "obter_propriedade_tipo_inteiro_em_vetor"
            | "obter_propriedade_tipo_cadeia_em_vetor" => {
                &[Arg::Integer, Arg::String, Arg::Integer]
            }
            _ => return None,
        }),
        "Internet" => Some(match function {
            "definir_tempo_limite" => &[Arg::Integer],
            "obter_texto" | "endereco_disponivel" => &[Arg::String],
            "baixar_imagem" => &[Arg::String, Arg::String],
            _ => return None,
        }),
        "ServicosWeb" => Some(match function {
            "obter_dados" | "excluir_dados" | "abrir_conexao" | "adicionar_parametros" => {
                &[Arg::String]
            }
            "publicar_dados" | "atualizar_dados" | "adicionar_cabecalho" => {
                &[Arg::String, Arg::String]
            }
            "fazer_requisicao" => &[Arg::Integer],
            _ => return None,
        }),
        "Mouse" => Some(match function {
            "botao_pressionado" => &[Arg::Integer],
            "algum_botao_pressionado"
            | "ler_botao"
            | "posicao_x"
            | "posicao_y"
            | "ocultar_cursor"
            | "exibir_cursor" => &[],
            _ => return None,
        }),
        "Teclado" => Some(match function {
            "tecla_pressionada" | "caracter_tecla" => &[Arg::Integer],
            "alguma_tecla_pressionada" | "ler_tecla" => &[],
            _ => return None,
        }),
        "Sons" => Some(match function {
            "carregar_som" => &[Arg::String],
            "liberar_som"
            | "pausar_som"
            | "interromper_som"
            | "definir_volume"
            | "obter_tamanho_musica"
            | "obter_posicao_atual_musica"
            | "obter_volume_reproducao" => &[Arg::Integer],
            "reproduzir_som" => &[Arg::Integer, Arg::Logical],
            "obter_volume" => &[],
            "definir_posicao_atual_musica" | "definir_volume_reproducao" => {
                &[Arg::Integer, Arg::Integer]
            }
            _ => return None,
        }),
        "Graficos" => Some(match function {
            "iniciar_modo_grafico" => &[Arg::Logical],
            "definir_dimensoes_janela" => &[Arg::Integer, Arg::Integer],
            "definir_titulo_janela" => &[Arg::String],
            "renderizar_imagem" => &[Arg::Integer, Arg::Integer],
            "carregar_imagem"
            | "carregar_fonte"
            | "definir_fonte_texto"
            | "largura_texto"
            | "altura_texto" => &[Arg::String],
            "definir_icone_janela" | "definir_cor" | "definir_rotacao" => &[Arg::Integer],
            "definir_tamanho_texto" | "definir_opacidade" => &[Arg::Real],
            "definir_estilo_texto" => &[Arg::Logical, Arg::Logical, Arg::Logical],
            "desenhar_texto" => &[Arg::Integer, Arg::Integer, Arg::String],
            "desenhar_poligono" => &[Arg::Array(Some(Ty::Integer), 2), Arg::Logical],
            "desenhar_retangulo" => &[
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Logical,
                Arg::Logical,
            ],
            "desenhar_elipse" => &[
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Logical,
            ],
            "desenhar_ponto" => &[Arg::Integer, Arg::Integer],
            "desenhar_linha" => &[Arg::Integer, Arg::Integer, Arg::Integer, Arg::Integer],
            "transformar_imagem" => &[
                Arg::Integer,
                Arg::Logical,
                Arg::Logical,
                Arg::Integer,
                Arg::Integer,
            ],
            "redimensionar_imagem" => &[Arg::Integer, Arg::Integer, Arg::Integer, Arg::Logical],
            "obter_cor_pixel" => &[Arg::Integer, Arg::Integer, Arg::Integer],
            "obter_RGB" => &[Arg::Integer, Arg::Integer],
            "transformar_porcao_imagem" => &[
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Logical,
                Arg::Logical,
                Arg::Integer,
                Arg::Integer,
            ],
            "desenhar_imagem" | "desenhar_quadro_atual_gif" => {
                &[Arg::Integer, Arg::Integer, Arg::Integer]
            }
            "salvar_imagem" => &[Arg::Integer, Arg::String],
            "desenhar_porcao_imagem" => &[
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
                Arg::Integer,
            ],
            "obter_intervalo_gif"
            | "obter_numero_quadros_gif"
            | "obter_numero_quadro_atual_gif"
            | "liberar_imagem"
            | "proximo_frame_gif"
            | "largura_imagem"
            | "altura_imagem" => &[Arg::Integer],
            "obter_quadro_gif" | "definir_quadro_gif" => &[Arg::Integer, Arg::Integer],
            "definir_gradiente" => &[Arg::Integer, Arg::Integer, Arg::Integer],
            "criar_cor" => &[Arg::Integer, Arg::Integer, Arg::Integer],
            "largura_janela"
            | "altura_janela"
            | "largura_tela"
            | "altura_tela"
            | "fechar_janela"
            | "minimizar_janela"
            | "restaurar_janela"
            | "ocultar_borda_janela"
            | "exibir_borda_janela"
            | "encerrar_modo_grafico"
            | "limpar"
            | "renderizar"
            | "entrar_modo_tela_cheia"
            | "sair_modo_tela_cheia" => &[],
            _ => return None,
        }),
        _ => None,
    }
}

pub(super) fn builtin_signature(
    library: &str,
    function: &str,
) -> Option<(Option<usize>, ValueType)> {
    let name = function;
    let (arity, result) = match library {
        "Matematica" => {
            let arity = match name {
                "potencia" | "raiz" | "arredondar" | "logaritmo" | "maior_numero"
                | "menor_numero" => 2,
                "seno" | "cosseno" | "tangente" | "valor_absoluto" => 1,
                _ => return None,
            };
            (arity, ValueType::Scalar(Type::Real))
        }
        "Texto" => {
            let (arity, ty) = match name {
                "numero_caracteres" | "posicao_texto" => {
                    (if name == "posicao_texto" { 3 } else { 1 }, Type::Integer)
                }
                "caixa_alta"
                | "caixa_baixa"
                | "substituir"
                | "preencher_a_esquerda"
                | "extrair_subtexto" => (
                    if matches!(
                        name,
                        "substituir" | "preencher_a_esquerda" | "extrair_subtexto"
                    ) {
                        3
                    } else {
                        1
                    },
                    Type::String,
                ),
                "obter_caracter" => (2, Type::Character),
                _ => return None,
            };
            (arity, ValueType::Scalar(ty))
        }
        "Tipos" => {
            let (arity, ty) = match name {
                "cadeia_e_real"
                | "cadeia_e_logico"
                | "cadeia_e_caracter"
                | "inteiro_e_caracter"
                | "inteiro_para_logico"
                | "caracter_e_inteiro"
                | "caracter_e_logico"
                | "caracter_para_logico" => (1, Type::Logical),
                "cadeia_e_inteiro" => (2, Type::Logical),
                "cadeia_para_inteiro" | "inteiro_para_cadeia" => (
                    2,
                    if name == "inteiro_para_cadeia" {
                        Type::String
                    } else {
                        Type::Integer
                    },
                ),
                "cadeia_para_caracter" | "inteiro_para_caracter" | "logico_para_caracter" => {
                    (1, Type::Character)
                }
                "cadeia_para_real" | "inteiro_para_real" => (1, Type::Real),
                "cadeia_para_logico" => (1, Type::Logical),
                "caracter_para_cadeia" | "logico_para_cadeia" | "real_para_cadeia" => {
                    (1, Type::String)
                }
                "caracter_para_inteiro" | "logico_para_inteiro" | "real_para_inteiro" => {
                    (1, Type::Integer)
                }
                _ => return None,
            };
            (arity, ValueType::Scalar(ty))
        }
        "Util" => match name {
            "numero_elementos" | "numero_linhas" | "numero_colunas" | "aguarde" => (
                1,
                if name == "aguarde" {
                    ValueType::Void
                } else {
                    ValueType::Scalar(Type::Integer)
                },
            ),
            "sorteia" => (2, ValueType::Scalar(Type::Integer)),
            "tempo_decorrido" => (0, ValueType::Scalar(Type::Integer)),
            "obter_diretorio_usuario" => (0, ValueType::Scalar(Type::String)),
            _ => return None,
        },
        "Calendario" => match name {
            "dia_mes_atual" | "dia_semana_atual" | "mes_atual" | "ano_atual" | "minuto_atual"
            | "segundo_atual" | "milisegundo_atual" => (0, ValueType::Scalar(Type::Integer)),
            "hora_atual" => (1, ValueType::Scalar(Type::Integer)),
            "dia_semana_completo" | "dia_semana_curto" | "dia_semana_abreviado" => {
                (3, ValueType::Scalar(Type::String))
            }
            _ => return None,
        },
        "Arquivos" => match name {
            "abrir_arquivo"
            | "escrever_linha"
            | "fechar_arquivo"
            | "substituir_texto"
            | "apagar_arquivo"
            | "criar_pasta"
            | "listar_pastas"
            | "listar_arquivos"
            | "listar_arquivos_por_tipo" => (
                match name {
                    "abrir_arquivo" | "escrever_linha" => 2,
                    "substituir_texto" => 4,
                    "listar_arquivos_por_tipo" => 3,
                    "listar_pastas" | "listar_arquivos" => 2,
                    _ => 1,
                },
                if name == "abrir_arquivo" {
                    ValueType::Scalar(Type::Integer)
                } else {
                    ValueType::Void
                },
            ),
            "fim_arquivo" | "arquivo_existe" => (1, ValueType::Scalar(Type::Logical)),
            "ler_linha" | "selecionar_arquivo" => (
                if name == "selecionar_arquivo" { 2 } else { 1 },
                ValueType::Scalar(Type::String),
            ),
            _ => return None,
        },
        "Objetos" => {
            let arity = match name {
                "criar_objeto" | "liberar" => 0,
                "criar_objeto_via_json"
                | "criar_objeto_via_xml"
                | "liberar_objeto"
                | "obter_json" => 1,
                "atribuir_propriedade" => 3,
                "obter_propriedade_tipo_objeto_em_vetor"
                | "obter_propriedade_tipo_caracter_em_vetor"
                | "obter_propriedade_tipo_logico_em_vetor"
                | "obter_propriedade_tipo_real_em_vetor"
                | "obter_propriedade_tipo_inteiro_em_vetor"
                | "obter_propriedade_tipo_cadeia_em_vetor" => 3,
                "obter_propriedade_tipo_inteiro"
                | "obter_propriedade_tipo_real"
                | "obter_propriedade_tipo_logico"
                | "obter_propriedade_tipo_caracter"
                | "obter_propriedade_tipo_cadeia"
                | "obter_propriedade_tipo_objeto"
                | "obter_tamanho_vetor_propriedade"
                | "contem_propriedade"
                | "tipo_propriedade" => 2,
                _ => return None,
            };
            let ty = match name {
                "liberar" | "liberar_objeto" | "atribuir_propriedade" => ValueType::Void,
                "obter_propriedade_tipo_real" | "obter_propriedade_tipo_real_em_vetor" => {
                    ValueType::Scalar(Type::Real)
                }
                "obter_propriedade_tipo_logico"
                | "obter_propriedade_tipo_logico_em_vetor"
                | "contem_propriedade" => ValueType::Scalar(Type::Logical),
                "obter_propriedade_tipo_caracter" | "obter_propriedade_tipo_caracter_em_vetor" => {
                    ValueType::Scalar(Type::Character)
                }
                "obter_propriedade_tipo_cadeia"
                | "obter_propriedade_tipo_cadeia_em_vetor"
                | "obter_json" => ValueType::Scalar(Type::String),
                _ => ValueType::Scalar(Type::Integer),
            };
            (arity, ty)
        }
        "Internet" => match name {
            "definir_tempo_limite" | "obter_texto" | "endereco_disponivel" => (
                1,
                match name {
                    "definir_tempo_limite" => ValueType::Void,
                    "endereco_disponivel" => ValueType::Scalar(Type::Logical),
                    _ => ValueType::Scalar(Type::String),
                },
            ),
            "baixar_imagem" => (2, ValueType::Scalar(Type::String)),
            _ => return None,
        },
        "ServicosWeb" => match name {
            "obter_dados" | "excluir_dados" | "abrir_conexao" | "adicionar_parametros" => (
                1,
                match name {
                    "abrir_conexao" | "adicionar_parametros" => ValueType::Void,
                    _ => ValueType::Scalar(Type::String),
                },
            ),
            "publicar_dados" | "atualizar_dados" | "adicionar_cabecalho" => (
                2,
                if name == "adicionar_cabecalho" {
                    ValueType::Void
                } else {
                    ValueType::Scalar(Type::String)
                },
            ),
            "fazer_requisicao" => (1, ValueType::Scalar(Type::String)),
            _ => return None,
        },
        "Mouse" => match name {
            "botao_pressionado" => (1, ValueType::Scalar(Type::Logical)),
            "algum_botao_pressionado" => (0, ValueType::Scalar(Type::Logical)),
            "ler_botao" | "posicao_x" | "posicao_y" => (0, ValueType::Scalar(Type::Integer)),
            "ocultar_cursor" | "exibir_cursor" => (0, ValueType::Void),
            _ => return None,
        },
        "Teclado" => match name {
            "tecla_pressionada" => (1, ValueType::Scalar(Type::Logical)),
            "alguma_tecla_pressionada" => (0, ValueType::Scalar(Type::Logical)),
            "ler_tecla" => (0, ValueType::Scalar(Type::Integer)),
            "caracter_tecla" => (1, ValueType::Scalar(Type::Character)),
            _ => return None,
        },
        "Sons" => match name {
            "carregar_som" => (1, ValueType::Scalar(Type::Integer)),
            "liberar_som" | "pausar_som" | "interromper_som" | "definir_volume" => {
                (1, ValueType::Void)
            }
            "reproduzir_som" => (2, ValueType::Scalar(Type::Integer)),
            "obter_tamanho_musica" | "obter_posicao_atual_musica" | "obter_volume_reproducao" => {
                (1, ValueType::Scalar(Type::Integer))
            }
            "obter_volume" => (0, ValueType::Scalar(Type::Integer)),
            "definir_posicao_atual_musica" | "definir_volume_reproducao" => (2, ValueType::Void),
            _ => return None,
        },
        "Graficos" => {
            let (arity, returns_integer) = match name {
                "iniciar_modo_grafico"
                | "definir_titulo_janela"
                | "carregar_fonte"
                | "definir_icone_janela"
                | "definir_cor"
                | "definir_fonte_texto"
                | "definir_tamanho_texto"
                | "definir_opacidade"
                | "definir_rotacao"
                | "proximo_frame_gif" => (1, false),
                "carregar_imagem" => (1, true),
                "liberar_imagem" => (1, false),
                "fechar_janela"
                | "minimizar_janela"
                | "restaurar_janela"
                | "ocultar_borda_janela"
                | "exibir_borda_janela"
                | "encerrar_modo_grafico"
                | "limpar"
                | "renderizar"
                | "entrar_modo_tela_cheia"
                | "sair_modo_tela_cheia"
                | "largura_janela"
                | "altura_janela"
                | "largura_tela"
                | "altura_tela" => (
                    0,
                    matches!(
                        name,
                        "largura_janela" | "altura_janela" | "largura_tela" | "altura_tela"
                    ),
                ),
                "definir_dimensoes_janela"
                | "desenhar_poligono"
                | "definir_quadro_gif"
                | "salvar_imagem" => (2, false),
                "renderizar_imagem" | "obter_RGB" | "obter_quadro_gif" => (2, true),
                "desenhar_retangulo" => (6, false),
                "desenhar_elipse" => (5, false),
                "desenhar_ponto" => (2, false),
                "desenhar_linha" => (4, false),
                "transformar_imagem" => (5, true),
                "redimensionar_imagem" => (4, true),
                "obter_cor_pixel" => (3, true),
                "transformar_porcao_imagem" => (9, true),
                "desenhar_imagem" | "desenhar_quadro_atual_gif" => (3, false),
                "desenhar_porcao_imagem" => (7, false),
                "obter_intervalo_gif"
                | "obter_numero_quadros_gif"
                | "obter_numero_quadro_atual_gif" => (1, true),
                "desenhar_texto" => (3, false),
                "definir_gradiente" | "definir_estilo_texto" | "criar_cor" => {
                    (3, matches!(name, "criar_cor"))
                }
                "largura_texto" | "altura_texto" | "largura_imagem" | "altura_imagem" => (1, true),
                _ => return None,
            };
            (
                arity,
                if returns_integer {
                    ValueType::Scalar(Type::Integer)
                } else {
                    ValueType::Void
                },
            )
        }
        _ => return None,
    };
    Some((Some(arity), result))
}
