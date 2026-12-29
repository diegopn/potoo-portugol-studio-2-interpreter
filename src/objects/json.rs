use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
};

use indexmap::IndexMap;

use super::{ObjectParseError, PropertyValue};

pub(super) struct JsonObjectMetadata {
    pub(super) object: Weak<RefCell<IndexMap<Vec<u16>, PropertyValue>>>,
    pub(super) properties: HashMap<Vec<u16>, JsonValueMetadata>,
}

#[derive(Clone)]
pub(super) enum JsonValueMetadata {
    Plain,
    LongInteger,
    BigInteger(String),
    Array(Vec<JsonValueMetadata>),
}

struct ParsedJsonValue {
    value: PropertyValue,
    metadata: JsonValueMetadata,
}

pub(super) fn object_key(object: &Rc<RefCell<IndexMap<Vec<u16>, PropertyValue>>>) -> usize {
    Rc::as_ptr(object) as usize
}

pub(super) fn parse_json_object(
    json: &str,
    maximum_values: usize,
) -> Result<
    Option<(
        IndexMap<Vec<u16>, PropertyValue>,
        HashMap<Vec<u16>, JsonValueMetadata>,
        HashMap<usize, JsonObjectMetadata>,
    )>,
    ObjectParseError,
> {
    let mut parser = JsonParser {
        source: json,
        position: 0,
        values_seen: 0,
        maximum_values,
        object_metadata: HashMap::new(),
    };
    let value = parser.parse_value(0).map_err(|_| {
        if parser.values_seen > parser.maximum_values {
            ObjectParseError::Limit
        } else {
            ObjectParseError::Invalid
        }
    })?;
    match value {
        ParsedJsonValue {
            value: PropertyValue::Object(object),
            ..
        } => {
            let root_metadata = parser
                .object_metadata
                .remove(&object_key(&object))
                .map(|metadata| metadata.properties)
                .unwrap_or_default();
            Ok(Some((
                object.borrow().clone(),
                root_metadata,
                parser.object_metadata,
            )))
        }
        ParsedJsonValue {
            value: PropertyValue::Null,
            ..
        } => Ok(None),
        _ => Err(ObjectParseError::Invalid),
    }
}

struct JsonParser<'a> {
    source: &'a str,
    position: usize,
    values_seen: usize,
    maximum_values: usize,
    object_metadata: HashMap<usize, JsonObjectMetadata>,
}

impl JsonParser<'_> {
    fn parse_value(&mut self, depth: usize) -> Result<ParsedJsonValue, ()> {
        self.skip_whitespace();
        if depth > 128 {
            return Err(());
        }
        self.values_seen = self.values_seen.checked_add(1).ok_or(())?;
        if self.values_seen > self.maximum_values {
            return Err(());
        }
        match self.peek()? {
            b'{' => self.parse_object(depth + 1).map(|object| ParsedJsonValue {
                value: PropertyValue::Object(object),
                metadata: JsonValueMetadata::Plain,
            }),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(|units| ParsedJsonValue {
                value: match String::from_utf16(&units) {
                    Ok(value) => PropertyValue::String(value),
                    Err(_) => PropertyValue::Utf16String(units),
                },
                metadata: JsonValueMetadata::Plain,
            }),
            b't' => {
                self.consume_literal(b"true")?;
                Ok(ParsedJsonValue {
                    value: PropertyValue::Logical(true),
                    metadata: JsonValueMetadata::Plain,
                })
            }
            b'f' => {
                self.consume_literal(b"false")?;
                Ok(ParsedJsonValue {
                    value: PropertyValue::Logical(false),
                    metadata: JsonValueMetadata::Plain,
                })
            }
            b'n' => {
                self.consume_literal(b"null")?;
                Ok(ParsedJsonValue {
                    value: PropertyValue::Null,
                    metadata: JsonValueMetadata::Plain,
                })
            }
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(()),
        }
    }

    fn parse_object(
        &mut self,
        depth: usize,
    ) -> Result<Rc<RefCell<IndexMap<Vec<u16>, PropertyValue>>>, ()> {
        self.position += 1;
        self.skip_whitespace();
        let mut object = IndexMap::new();
        let mut metadata = HashMap::new();
        if self.consume_if(b'}') {
            return Ok(self.finish_object(object, metadata));
        }
        loop {
            self.skip_whitespace();
            let name = self.parse_string()?;
            self.skip_whitespace();
            self.consume(b':')?;
            let parsed = self.parse_value(depth)?;
            if matches!(parsed.metadata, JsonValueMetadata::Plain) {
                metadata.remove(&name);
            } else {
                metadata.insert(name.clone(), parsed.metadata);
            }
            object.insert(name, parsed.value);
            self.skip_whitespace();
            if self.consume_if(b'}') {
                return Ok(self.finish_object(object, metadata));
            }
            self.consume(b',')?;
        }
    }

    fn finish_object(
        &mut self,
        properties: IndexMap<Vec<u16>, PropertyValue>,
        metadata: HashMap<Vec<u16>, JsonValueMetadata>,
    ) -> Rc<RefCell<IndexMap<Vec<u16>, PropertyValue>>> {
        let object = Rc::new(RefCell::new(properties));
        if !metadata.is_empty() {
            self.object_metadata.insert(
                object_key(&object),
                JsonObjectMetadata {
                    object: Rc::downgrade(&object),
                    properties: metadata,
                },
            );
        }
        object
    }

    fn parse_array(&mut self, depth: usize) -> Result<ParsedJsonValue, ()> {
        self.position += 1;
        self.skip_whitespace();
        let mut array: Vec<ParsedJsonValue> = Vec::new();
        if self.consume_if(b']') {
            return Ok(ParsedJsonValue {
                value: PropertyValue::Array(Vec::new()),
                metadata: JsonValueMetadata::Plain,
            });
        }
        loop {
            let parsed = self.parse_value(depth)?;
            array.push(parsed);
            self.skip_whitespace();
            if self.consume_if(b']') {
                let metadata = if array
                    .iter()
                    .any(|value| !matches!(&value.metadata, JsonValueMetadata::Plain))
                {
                    JsonValueMetadata::Array(
                        array.iter().map(|value| value.metadata.clone()).collect(),
                    )
                } else {
                    JsonValueMetadata::Plain
                };
                return Ok(ParsedJsonValue {
                    value: PropertyValue::Array(
                        array.into_iter().map(|value| value.value).collect(),
                    ),
                    metadata,
                });
            }
            self.consume(b',')?;
        }
    }

    fn parse_string(&mut self) -> Result<Vec<u16>, ()> {
        self.consume(b'"')?;
        let mut result = Vec::new();
        loop {
            let byte = *self.source.as_bytes().get(self.position).ok_or(())?;
            match byte {
                b'"' => {
                    self.position += 1;
                    return Ok(result);
                }
                b'\\' => {
                    self.position += 1;
                    let escaped = *self.source.as_bytes().get(self.position).ok_or(())?;
                    self.position += 1;
                    result.push(match escaped {
                        b'"' => b'"' as u16,
                        b'\\' => b'\\' as u16,
                        b'/' => b'/' as u16,
                        b'b' => 8,
                        b'f' => 12,
                        b'n' => 10,
                        b'r' => 13,
                        b't' => 9,
                        b'u' => self.parse_hex_quad()?,
                        _ => return Err(()),
                    });
                }
                0x00..=0x1F => return Err(()),
                _ => {
                    let character = self.source[self.position..].chars().next().ok_or(())?;
                    result.extend(character.encode_utf16(&mut [0; 2]).iter().copied());
                    self.position += character.len_utf8();
                }
            }
        }
    }

    fn parse_hex_quad(&mut self) -> Result<u16, ()> {
        let end = self.position.checked_add(4).ok_or(())?;
        let digits = self.source.get(self.position..end).ok_or(())?;
        let value = u16::from_str_radix(digits, 16).map_err(|_| ())?;
        self.position = end;
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<ParsedJsonValue, ()> {
        let start = self.position;
        self.consume_if(b'-');
        if self.consume_if(b'0') {
            if self.peek().is_ok_and(|byte| byte.is_ascii_digit()) {
                return Err(());
            }
        } else {
            self.consume_digits()?;
        }
        let mut real = false;
        if self.consume_if(b'.') {
            real = true;
            self.consume_digits()?;
        }
        if self.consume_if(b'e') || self.consume_if(b'E') {
            real = true;
            if !self.consume_if(b'+') {
                self.consume_if(b'-');
            }
            self.consume_digits()?;
        }
        let text = self.source.get(start..self.position).ok_or(())?;
        if real {
            let value = text.parse::<f64>().map_err(|_| ())?;
            Ok(ParsedJsonValue {
                value: PropertyValue::Real(value),
                metadata: JsonValueMetadata::Plain,
            })
        } else {
            match text.parse::<i64>() {
                Ok(value) if i32::try_from(value).is_ok() => Ok(ParsedJsonValue {
                    value: PropertyValue::Integer(value),
                    metadata: JsonValueMetadata::Plain,
                }),
                Ok(value) => Ok(ParsedJsonValue {
                    value: PropertyValue::Integer(value),
                    metadata: JsonValueMetadata::LongInteger,
                }),
                Err(_) => Ok(ParsedJsonValue {
                    value: PropertyValue::Null,
                    metadata: JsonValueMetadata::BigInteger(text.to_owned()),
                }),
            }
        }
    }

    fn consume_digits(&mut self) -> Result<(), ()> {
        let start = self.position;
        while self.peek().is_ok_and(|byte| byte.is_ascii_digit()) {
            self.position += 1;
        }
        if start == self.position {
            Err(())
        } else {
            Ok(())
        }
    }

    fn consume_literal(&mut self, literal: &[u8]) -> Result<(), ()> {
        if self
            .source
            .as_bytes()
            .get(self.position..self.position + literal.len())
            != Some(literal)
        {
            return Err(());
        }
        self.position += literal.len();
        Ok(())
    }

    fn consume(&mut self, expected: u8) -> Result<(), ()> {
        if self.consume_if(expected) {
            Ok(())
        } else {
            Err(())
        }
    }

    fn consume_if(&mut self, expected: u8) -> bool {
        if self.source.as_bytes().get(self.position) == Some(&expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn peek(&self) -> Result<u8, ()> {
        self.source.as_bytes().get(self.position).copied().ok_or(())
    }

    fn skip_whitespace(&mut self) {
        while self
            .peek()
            .is_ok_and(|byte| matches!(byte, b' ' | b'\n' | b'\r' | b'\t'))
        {
            self.position += 1;
        }
    }
}

pub(super) struct JsonOutput {
    text: String,
    limit: usize,
    exceeded: bool,
}

impl JsonOutput {
    pub(super) fn new(limit: usize) -> Self {
        Self {
            text: String::new(),
            limit,
            exceeded: false,
        }
    }

    pub(super) fn finish(self) -> Option<String> {
        (!self.exceeded).then_some(self.text)
    }

    fn push_str(&mut self, text: &str) {
        if self.exceeded || text.len() > self.limit.saturating_sub(self.text.len()) {
            self.exceeded = true;
        } else {
            self.text.push_str(text);
        }
    }

    fn push(&mut self, character: char) {
        self.push_str(character.encode_utf8(&mut [0; 4]));
    }
}

pub(super) fn write_json(
    value: &PropertyValue,
    depth: usize,
    output: &mut JsonOutput,
    json_metadata: &HashMap<usize, JsonObjectMetadata>,
    value_metadata: Option<&JsonValueMetadata>,
) {
    if output.exceeded {
        return;
    }
    if let Some(JsonValueMetadata::BigInteger(value)) = value_metadata {
        output.push_str(value);
        return;
    }
    match value {
        PropertyValue::Integer(value) => output.push_str(&value.to_string()),
        PropertyValue::Real(value) if !value.is_finite() => {
            let text = if value.is_nan() {
                "NaN"
            } else if value.is_sign_negative() {
                "-Infinity"
            } else {
                "Infinity"
            };
            write_json_string(text, output);
        }
        PropertyValue::Real(value) => {
            let value = value.to_string();
            output.push_str(&value);
            if !value
                .chars()
                .any(|character| matches!(character, '.' | 'e' | 'E'))
            {
                output.push_str(".0");
            }
        }
        PropertyValue::Logical(value) => output.push_str(if *value { "true" } else { "false" }),
        PropertyValue::Character(value) => write_json_string(&value.to_string(), output),
        PropertyValue::String(value) => write_json_string(value, output),
        PropertyValue::Utf16Character(value) => write_json_units(&[*value], output),
        PropertyValue::Utf16String(value) => write_json_units(value, output),
        PropertyValue::Object(object) => {
            let properties = json_metadata
                .get(&object_key(object))
                .map(|metadata| &metadata.properties);
            let object = object.borrow();
            if object.is_empty() {
                output.push_str("{}");
                return;
            }
            output.push_str("{\n");
            for (index, (key, value)) in object.iter().enumerate() {
                if output.exceeded {
                    return;
                }
                write_indent(depth + 1, output);
                write_json_units(key, output);
                output.push_str(" : ");
                write_json(
                    value,
                    depth + 1,
                    output,
                    json_metadata,
                    properties.and_then(|properties| properties.get(key)),
                );
                if index + 1 < object.len() {
                    output.push(',');
                }
                output.push('\n');
            }
            write_indent(depth, output);
            output.push('}');
        }
        PropertyValue::Array(values) => {
            if values.is_empty() {
                output.push_str("[]");
                return;
            }
            if values.iter().all(|value| {
                matches!(
                    value,
                    PropertyValue::Integer(_)
                        | PropertyValue::Real(_)
                        | PropertyValue::Logical(_)
                        | PropertyValue::Character(_)
                        | PropertyValue::String(_)
                        | PropertyValue::Utf16Character(_)
                        | PropertyValue::Utf16String(_)
                        | PropertyValue::Null
                )
            }) {
                output.push_str("[ ");
                for (index, value) in values.iter().enumerate() {
                    if output.exceeded {
                        return;
                    }
                    if index > 0 {
                        output.push_str(", ");
                    }
                    let element_metadata = match value_metadata {
                        Some(JsonValueMetadata::Array(values)) => values.get(index),
                        _ => None,
                    };
                    write_json(value, depth + 1, output, json_metadata, element_metadata);
                }
                output.push_str(" ]");
                return;
            }
            output.push_str("[\n");
            for (index, value) in values.iter().enumerate() {
                if output.exceeded {
                    return;
                }
                write_indent(depth + 1, output);
                let element_metadata = match value_metadata {
                    Some(JsonValueMetadata::Array(values)) => values.get(index),
                    _ => None,
                };
                write_json(value, depth + 1, output, json_metadata, element_metadata);
                if index + 1 < values.len() {
                    output.push(',');
                }
                output.push('\n');
            }
            write_indent(depth, output);
            output.push(']');
        }
        PropertyValue::Null => output.push_str("null"),
    }
}

fn write_json_units(units: &[u16], output: &mut JsonOutput) {
    output.push('"');
    for character in char::decode_utf16(units.iter().copied()) {
        if output.exceeded {
            return;
        }
        match character {
            Ok(character) => write_json_character(character, output),
            Err(error) => output.push_str(&format!("\\u{:04x}", error.unpaired_surrogate())),
        }
    }
    output.push('"');
}

fn write_json_string(value: &str, output: &mut JsonOutput) {
    output.push('"');
    for character in value.chars() {
        if output.exceeded {
            return;
        }
        write_json_character(character, output);
    }
    output.push('"');
}

fn write_json_character(character: char, output: &mut JsonOutput) {
    match character {
        '"' => output.push_str("\\\""),
        '\\' => output.push_str("\\\\"),
        '\n' => output.push_str("\\n"),
        '\r' => output.push_str("\\r"),
        '\t' => output.push_str("\\t"),
        character if character <= '\u{001F}' => {
            output.push_str(&format!("\\u{:04x}", character as u32));
        }
        character => output.push(character),
    }
}

fn write_indent(depth: usize, output: &mut JsonOutput) {
    for _ in 0..depth {
        output.push_str("  ");
    }
}
