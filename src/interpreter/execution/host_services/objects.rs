use super::*;

impl<'a> Interpreter<'a> {
    pub(in crate::interpreter) fn call_objects_builtin(
        &mut self,
        name: &str,
        arguments: &[Value],
        expression: &Expression,
    ) -> Result<Option<Value>, Diagnostic> {
        let function_name = name.to_owned();
        let arity = match function_name.as_str() {
            "criar_objeto" | "liberar" => 0,
            "criar_objeto_via_json" | "criar_objeto_via_xml" | "liberar_objeto" | "obter_json" => 1,
            "atribuir_propriedade" => 3,
            "obter_propriedade_tipo_inteiro"
            | "obter_propriedade_tipo_real"
            | "obter_propriedade_tipo_logico"
            | "obter_propriedade_tipo_caracter"
            | "obter_propriedade_tipo_cadeia"
            | "obter_propriedade_tipo_objeto"
            | "obter_tamanho_vetor_propriedade"
            | "contem_propriedade"
            | "tipo_propriedade" => 2,
            "obter_propriedade_tipo_objeto_em_vetor"
            | "obter_propriedade_tipo_caracter_em_vetor"
            | "obter_propriedade_tipo_logico_em_vetor"
            | "obter_propriedade_tipo_real_em_vetor"
            | "obter_propriedade_tipo_inteiro_em_vetor"
            | "obter_propriedade_tipo_cadeia_em_vetor" => 3,
            _ => return Ok(None),
        };
        if arguments.len() != arity {
            return Err(runtime_error(
                expression,
                format!("a função 'Objetos.{name}' espera {arity} argumento(s)"),
            ));
        }
        let text_argument = |index: usize| -> Result<Vec<u16>, Diagnostic> {
            arguments[index].text_units().ok_or_else(|| {
                runtime_error(
                    expression,
                    format!(
                        "esperado um texto, recebido {}",
                        arguments[index].type_name()
                    ),
                )
            })
        };
        let object_handle = |index: usize| arguments[index].as_integer(expression);
        let object_error = |message: String| {
            runtime_error(expression, format!("falha em 'Objetos.{name}': {message}"))
        };

        let value = match function_name.as_str() {
            "criar_objeto" => Value::Integer(self.objects.create().map_err(object_error)?),
            "criar_objeto_via_json" => {
                let json = text_argument(0)?;
                Value::Integer(
                    self.objects
                        .create_json(
                            &crate::utf16_json_text(&json),
                            self.array_element_limit.max(1),
                        )
                        .map_err(object_error)?,
                )
            }
            "criar_objeto_via_xml" => {
                let xml = text_argument(0)?;
                Value::Integer(
                    self.objects
                        .create_xml(
                            &String::from_utf16(&xml).map_err(|_| {
                                object_error("XML contém unidades UTF-16 isoladas".to_owned())
                            })?,
                            self.array_element_limit.max(1),
                        )
                        .map_err(object_error)?,
                )
            }
            "atribuir_propriedade" => {
                let handle = object_handle(0)?;
                let name = text_argument(1)?;
                let value = property_value_from_runtime(&arguments[2]);
                self.objects
                    .set(handle, &name, value)
                    .map_err(object_error)?;
                Value::Null
            }
            "obter_propriedade_tipo_inteiro" => {
                let property = self
                    .objects
                    .get(object_handle(0)?, &text_argument(1)?)
                    .map_err(object_error)?;
                match property {
                    PropertyValue::Integer(value) => Value::Integer(value),
                    _ => return Err(object_error("tipo da propriedade não é inteiro".to_owned())),
                }
            }
            "obter_propriedade_tipo_real" => {
                let property = self
                    .objects
                    .get(object_handle(0)?, &text_argument(1)?)
                    .map_err(object_error)?;
                match property {
                    PropertyValue::Real(value) => Value::Real(value),
                    _ => return Err(object_error("tipo da propriedade não é real".to_owned())),
                }
            }
            "obter_propriedade_tipo_logico" => {
                let property = self
                    .objects
                    .get(object_handle(0)?, &text_argument(1)?)
                    .map_err(object_error)?;
                match property {
                    PropertyValue::Logical(value) => Value::Logical(value),
                    _ => return Err(object_error("tipo da propriedade não é lógico".to_owned())),
                }
            }
            "obter_propriedade_tipo_caracter" => {
                let property = self
                    .objects
                    .get(object_handle(0)?, &text_argument(1)?)
                    .map_err(object_error)?;
                match property {
                    PropertyValue::Character(value) => Value::Character(value),
                    PropertyValue::Utf16Character(value) => Value::from_unit(value),
                    PropertyValue::Utf16String(value) => value
                        .first()
                        .copied()
                        .map(Value::from_unit)
                        .ok_or_else(|| object_error("a cadeia está vazia".to_owned()))?,
                    PropertyValue::String(value) => value
                        .encode_utf16()
                        .next()
                        .map(Value::from_unit)
                        .ok_or_else(|| object_error("a cadeia está vazia".to_owned()))?,
                    _ => {
                        return Err(object_error(
                            "tipo da propriedade não pode ser convertido em caracter".to_owned(),
                        ));
                    }
                }
            }
            "obter_propriedade_tipo_cadeia" => {
                let property = self
                    .objects
                    .get(object_handle(0)?, &text_argument(1)?)
                    .map_err(object_error)?;
                match property {
                    PropertyValue::String(value) => Value::String(value),
                    PropertyValue::Utf16String(value) => Value::Utf16String(value),
                    _ => return Err(object_error("tipo da propriedade não é cadeia".to_owned())),
                }
            }
            "obter_propriedade_tipo_objeto" => {
                let property = self
                    .objects
                    .get(object_handle(0)?, &text_argument(1)?)
                    .map_err(object_error)?;
                Value::Integer(self.objects.nested_object(property).map_err(object_error)?)
            }
            "obter_propriedade_tipo_objeto_em_vetor" => {
                let property = self
                    .objects
                    .get_from_array(
                        object_handle(0)?,
                        &text_argument(1)?,
                        usize::try_from(object_handle(2)?)
                            .map_err(|_| runtime_error(expression, "índice inválido"))?,
                    )
                    .map_err(object_error)?;
                Value::Integer(self.objects.nested_object(property).map_err(object_error)?)
            }
            "obter_propriedade_tipo_caracter_em_vetor"
            | "obter_propriedade_tipo_logico_em_vetor"
            | "obter_propriedade_tipo_real_em_vetor"
            | "obter_propriedade_tipo_inteiro_em_vetor"
            | "obter_propriedade_tipo_cadeia_em_vetor" => {
                let handle = object_handle(0)?;
                let property_name = text_argument(1)?;
                let index = usize::try_from(object_handle(2)?)
                    .map_err(|_| runtime_error(expression, "índice inválido"))?;
                let property = self
                    .objects
                    .get_from_array(handle, &property_name, index)
                    .map_err(object_error)?;
                match (function_name.as_str(), property) {
                    ("obter_propriedade_tipo_caracter_em_vetor", PropertyValue::Character(c)) => {
                        Value::Character(c)
                    }
                    ("obter_propriedade_tipo_caracter_em_vetor", PropertyValue::String(value)) => {
                        value
                            .encode_utf16()
                            .next()
                            .map(Value::from_unit)
                            .ok_or_else(|| object_error("a cadeia está vazia".to_owned()))?
                    }
                    ("obter_propriedade_tipo_logico_em_vetor", PropertyValue::Logical(value)) => {
                        Value::Logical(value)
                    }
                    ("obter_propriedade_tipo_real_em_vetor", PropertyValue::Real(value)) => {
                        Value::Real(value)
                    }
                    ("obter_propriedade_tipo_inteiro_em_vetor", PropertyValue::Integer(value)) => {
                        Value::Integer(value)
                    }
                    ("obter_propriedade_tipo_cadeia_em_vetor", PropertyValue::String(value)) => {
                        Value::String(value)
                    }
                    (
                        "obter_propriedade_tipo_cadeia_em_vetor",
                        PropertyValue::Utf16String(value),
                    ) => Value::Utf16String(value),
                    (
                        "obter_propriedade_tipo_caracter_em_vetor",
                        PropertyValue::Utf16String(value),
                    ) => value
                        .first()
                        .copied()
                        .map(Value::from_unit)
                        .ok_or_else(|| object_error("a cadeia está vazia".to_owned()))?,
                    (
                        "obter_propriedade_tipo_caracter_em_vetor",
                        PropertyValue::Utf16Character(value),
                    ) => Value::from_unit(value),
                    _ => {
                        return Err(object_error(
                            "tipo do elemento do vetor não corresponde à função".to_owned(),
                        ));
                    }
                }
            }
            "obter_tamanho_vetor_propriedade" => Value::Integer(
                self.objects
                    .array_len(object_handle(0)?, &text_argument(1)?)
                    .map_err(object_error)? as i64,
            ),
            "liberar_objeto" => {
                self.objects
                    .release(object_handle(0)?)
                    .map_err(object_error)?;
                Value::Null
            }
            "liberar" => {
                self.objects.release_all();
                Value::Null
            }
            "obter_json" => Value::String(
                self.objects
                    .json(object_handle(0)?, self.string_limit)
                    .map_err(object_error)?,
            ),
            "contem_propriedade" => Value::Logical(
                self.objects
                    .contains(object_handle(0)?, &text_argument(1)?)
                    .map_err(object_error)?,
            ),
            "tipo_propriedade" => Value::Integer(
                self.objects
                    .type_code(object_handle(0)?, &text_argument(1)?)
                    .map_err(object_error)?,
            ),
            _ => unreachable!("validated object library function"),
        };
        Ok(Some(value))
    }
}
