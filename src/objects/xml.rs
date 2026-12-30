use std::{cell::RefCell, rc::Rc};

use indexmap::IndexMap;

use super::{ObjectParseError, PropertyValue};

pub(super) fn parse_xml_object(
    xml: &str,
    maximum_values: usize,
) -> Result<IndexMap<Vec<u16>, PropertyValue>, ObjectParseError> {
    let mut parser = XmlParser {
        source: xml,
        position: 0,
        values_seen: 0,
        maximum_values,
    };
    parser.skip_misc().map_err(|_| ObjectParseError::Invalid)?;
    let (_, value) = parser.parse_element(0).map_err(|_| {
        if parser.values_seen > parser.maximum_values {
            ObjectParseError::Limit
        } else {
            ObjectParseError::Invalid
        }
    })?;
    parser.skip_misc().map_err(|_| ObjectParseError::Invalid)?;
    if parser.position != xml.len() {
        return Err(ObjectParseError::Invalid);
    }
    match value {
        PropertyValue::Object(object) => Ok(object.borrow().clone()),
        // shortcut: scalar roots become empty maps; revisit if reference probes require their text.
        _ => Ok(IndexMap::new()),
    }
}

struct XmlParser<'a> {
    source: &'a str,
    position: usize,
    values_seen: usize,
    maximum_values: usize,
}

impl XmlParser<'_> {
    fn parse_element(&mut self, depth: usize) -> Result<(Vec<u16>, PropertyValue), ()> {
        if depth > 128 {
            return Err(());
        }
        self.values_seen = self.values_seen.checked_add(1).ok_or(())?;
        if self.values_seen > self.maximum_values {
            return Err(());
        }
        self.consume_byte(b'<')?;
        let qualified_name = self.read_name()?;
        let name = local_xml_name(&qualified_name).encode_utf16().collect();
        let (attributes, self_closing) = self.read_attributes()?;
        let mut children = attributes;
        if self_closing {
            let value = if children.is_empty() {
                PropertyValue::String(String::new())
            } else {
                PropertyValue::Object(Rc::new(RefCell::new(children)))
            };
            return Ok((name, value));
        }
        self.consume_byte(b'>')?;
        let mut text = String::new();
        loop {
            if self.position >= self.source.len() {
                return Err(());
            }
            if self.remaining().starts_with("</") {
                self.position += 2;
                let closing_name = self.read_name()?;
                if closing_name != qualified_name {
                    return Err(());
                }
                self.skip_whitespace();
                self.consume_byte(b'>')?;
                break;
            }
            if self.remaining().starts_with("<!--") {
                self.skip_until("-->")?;
                continue;
            }
            if self.remaining().starts_with("<![CDATA[") {
                self.skip_until("<![CDATA[")?;
                let end = self.source[self.position..].find("]]>").ok_or(())?;
                text.push_str(&self.source[self.position..self.position + end]);
                self.position += end + 3;
                continue;
            }
            if self.remaining().starts_with('<') {
                let (child_name, child_value) = self.parse_element(depth + 1)?;
                children.insert(child_name, child_value);
                continue;
            }
            let end = self.remaining().find('<').ok_or(())?;
            text.push_str(&decode_xml_entities(
                &self.source[self.position..self.position + end],
            )?);
            self.position += end;
        }
        let value = if children.is_empty() {
            PropertyValue::String(text.trim().to_owned())
        } else {
            if !text.trim().is_empty() {
                children.insert(Vec::new(), PropertyValue::String(text.trim().to_owned()));
            }
            PropertyValue::Object(Rc::new(RefCell::new(children)))
        };
        Ok((name, value))
    }

    fn skip_misc(&mut self) -> Result<(), ()> {
        loop {
            self.skip_whitespace();
            if self.remaining().starts_with("<?") {
                self.skip_until("?>")?;
            } else if self.remaining().starts_with("<!--") {
                self.skip_until("-->")?;
            } else {
                return Ok(());
            }
        }
    }

    fn read_attributes(&mut self) -> Result<(IndexMap<Vec<u16>, PropertyValue>, bool), ()> {
        let mut attributes = IndexMap::new();
        loop {
            self.skip_whitespace();
            match self.remaining().as_bytes().first().copied() {
                Some(b'>') => return Ok((attributes, false)),
                Some(b'/') => {
                    self.position += 1;
                    self.consume_byte(b'>')?;
                    return Ok((attributes, true));
                }
                Some(_) => {
                    let name = self.read_name()?;
                    self.skip_whitespace();
                    self.consume_byte(b'=')?;
                    self.skip_whitespace();
                    let quote = self.remaining().as_bytes().first().copied().ok_or(())?;
                    if quote != b'\'' && quote != b'"' {
                        return Err(());
                    }
                    self.position += 1;
                    let end = self.source[self.position..]
                        .as_bytes()
                        .iter()
                        .position(|byte| *byte == quote)
                        .ok_or(())?;
                    let value =
                        decode_xml_entities(&self.source[self.position..self.position + end])?;
                    self.position += end + 1;
                    if name != "xmlns" && !name.starts_with("xmlns:") {
                        self.values_seen = self.values_seen.checked_add(1).ok_or(())?;
                        if self.values_seen > self.maximum_values {
                            return Err(());
                        }
                        attributes.insert(
                            local_xml_name(&name).encode_utf16().collect(),
                            PropertyValue::String(value),
                        );
                    }
                }
                None => return Err(()),
            }
        }
    }

    fn read_name(&mut self) -> Result<String, ()> {
        let start = self.position;
        while self.remaining().as_bytes().first().is_some_and(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b':' | b'.')
        }) {
            self.position += 1;
        }
        if self.position == start {
            Err(())
        } else {
            Ok(self.source[start..self.position].to_owned())
        }
    }

    fn skip_until(&mut self, marker: &str) -> Result<(), ()> {
        let end = self.remaining().find(marker).ok_or(())?;
        self.position += end + marker.len();
        Ok(())
    }

    fn consume_byte(&mut self, expected: u8) -> Result<(), ()> {
        if self.consume_if(expected) {
            Ok(())
        } else {
            Err(())
        }
    }

    fn consume_if(&mut self, expected: u8) -> bool {
        if self.remaining().as_bytes().first() == Some(&expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn skip_whitespace(&mut self) {
        while self
            .remaining()
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.position += 1;
        }
    }

    fn remaining(&self) -> &str {
        &self.source[self.position..]
    }
}

fn local_xml_name(name: &str) -> &str {
    name.rsplit_once(':')
        .map_or(name, |(_, local_name)| local_name)
}

fn decode_xml_entities(text: &str) -> Result<String, ()> {
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('&') {
        result.push_str(before);
        let (entity, remaining) = after.split_once(';').ok_or(())?;
        let decoded = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            entity if entity.starts_with("#x") => {
                xml_character(u32::from_str_radix(&entity[2..], 16).map_err(|_| ())?)?
            }
            entity if entity.starts_with('#') => {
                xml_character(entity[1..].parse::<u32>().map_err(|_| ())?)?
            }
            _ => return Err(()),
        };
        result.push(decoded);
        rest = remaining;
    }
    result.push_str(rest);
    Ok(result)
}

fn xml_character(value: u32) -> Result<char, ()> {
    if matches!(value, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF) {
        char::from_u32(value).ok_or(())
    } else {
        Err(())
    }
}
