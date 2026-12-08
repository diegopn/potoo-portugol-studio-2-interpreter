mod json;
mod xml;

use json::{JsonObjectMetadata, JsonValueMetadata, object_key, parse_json_object, write_json};
use xml::parse_xml_object;

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use indexmap::IndexMap;

#[derive(Clone, Debug)]
pub(crate) enum PropertyValue {
    Integer(i64),
    Real(f64),
    Logical(bool),
    Character(char),
    String(String),
    Object(Rc<RefCell<IndexMap<String, PropertyValue>>>),
    Array(Vec<PropertyValue>),
    Null,
}

#[derive(Default)]
pub(crate) struct ObjectStore {
    objects: HashMap<i64, Rc<RefCell<IndexMap<String, PropertyValue>>>>,
    null_objects: HashSet<i64>,
    json_metadata: HashMap<usize, JsonObjectMetadata>,
    next_handle: i64,
}

impl ObjectStore {
    pub(crate) fn create(&mut self) -> i64 {
        let handle = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1);
        self.objects
            .insert(handle, Rc::new(RefCell::new(IndexMap::new())));
        handle
    }

    pub(crate) fn create_json(&mut self, json: &str, maximum_values: usize) -> i64 {
        match parse_json_object(json, maximum_values) {
            Ok(Some((object, root_metadata, nested_metadata))) => {
                self.insert_json(object, root_metadata, nested_metadata)
            }
            Ok(None) => self.insert_null(),
            Err(()) => self.insert(IndexMap::new()),
        }
    }

    pub(crate) fn create_xml(&mut self, xml: &str, maximum_values: usize) -> i64 {
        let object = parse_xml_object(xml, maximum_values).unwrap_or_default();
        self.insert(object)
    }

    fn insert(&mut self, object: IndexMap<String, PropertyValue>) -> i64 {
        self.insert_shared(Rc::new(RefCell::new(object)))
    }

    fn insert_null(&mut self) -> i64 {
        let handle = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1);
        self.null_objects.insert(handle);
        handle
    }

    fn insert_json(
        &mut self,
        object: IndexMap<String, PropertyValue>,
        root_metadata: HashMap<String, JsonValueMetadata>,
        mut nested_metadata: HashMap<usize, JsonObjectMetadata>,
    ) -> i64 {
        let object = Rc::new(RefCell::new(object));
        if !root_metadata.is_empty() {
            nested_metadata.insert(
                object_key(&object),
                JsonObjectMetadata {
                    object: Rc::downgrade(&object),
                    properties: root_metadata,
                },
            );
        }
        self.json_metadata.extend(nested_metadata);
        let handle = self.insert_shared(object);
        self.prune_json_metadata();
        handle
    }

    fn insert_shared(&mut self, object: Rc<RefCell<IndexMap<String, PropertyValue>>>) -> i64 {
        let handle = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1);
        self.objects.insert(handle, object);
        handle
    }

    pub(crate) fn set(
        &mut self,
        handle: i64,
        name: &str,
        value: PropertyValue,
    ) -> Result<(), String> {
        let object = self.get_object(handle)?;
        object.borrow_mut().insert(name.to_owned(), value);
        let key = object_key(object);
        let remove_metadata = if let Some(metadata) = self.json_metadata.get_mut(&key) {
            metadata.properties.remove(name);
            metadata.properties.is_empty()
        } else {
            false
        };
        if remove_metadata {
            self.json_metadata.remove(&key);
        }
        self.prune_json_metadata();
        Ok(())
    }

    pub(crate) fn get(&self, handle: i64, name: &str) -> Result<PropertyValue, String> {
        let object = self.get_object(handle)?;
        let property = object.borrow().get(name).cloned().ok_or_else(|| {
            missing_property(name, object.borrow().keys().cloned().collect::<Vec<_>>())
        })?;
        if matches!(property, PropertyValue::Character(_))
            || matches!(
                self.value_metadata(object, name),
                Some(JsonValueMetadata::LongInteger | JsonValueMetadata::BigInteger(_))
            )
        {
            return Err(format!("tipo da propriedade não corresponde a '{name}'"));
        }
        Ok(property)
    }

    pub(crate) fn get_from_array(
        &self,
        handle: i64,
        name: &str,
        index: usize,
    ) -> Result<PropertyValue, String> {
        let property = self.get(handle, name)?;
        let PropertyValue::Array(values) = property else {
            return Err(format!("a propriedade '{name}' não é um vetor"));
        };
        let value = values.get(index).cloned().ok_or_else(|| {
            format!("índice {index} inválido para o vetor da propriedade '{name}'")
        })?;
        if matches!(value, PropertyValue::Character(_))
            || matches!(
                self.array_value_metadata(handle, name, index),
                Some(JsonValueMetadata::LongInteger | JsonValueMetadata::BigInteger(_))
            )
        {
            return Err(format!(
                "tipo do elemento do vetor não corresponde à propriedade '{name}'"
            ));
        }
        Ok(value)
    }

    pub(crate) fn array_len(&self, handle: i64, name: &str) -> Result<usize, String> {
        match self.get(handle, name)? {
            PropertyValue::Array(values) => Ok(values.len()),
            _ => Err(format!("a propriedade '{name}' não é um vetor")),
        }
    }

    pub(crate) fn nested_object(&mut self, value: PropertyValue) -> Result<i64, String> {
        let PropertyValue::Object(object) = value else {
            return Err("o tipo da propriedade não é objeto".to_owned());
        };
        let handle = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1);
        self.objects.insert(handle, object);
        Ok(handle)
    }

    pub(crate) fn contains(&self, handle: i64, name: &str) -> Result<bool, String> {
        Ok(self.get_object(handle)?.borrow().contains_key(name))
    }

    pub(crate) fn type_code(&self, handle: i64, name: &str) -> Result<i64, String> {
        let object = self.get_object(handle)?;
        let value = object.borrow().get(name).cloned().ok_or_else(|| {
            missing_property(name, object.borrow().keys().cloned().collect::<Vec<_>>())
        })?;
        if matches!(value, PropertyValue::Character(_))
            || matches!(
                self.value_metadata(object, name),
                Some(JsonValueMetadata::LongInteger | JsonValueMetadata::BigInteger(_))
            )
        {
            return Ok(0);
        }
        Ok(match value {
            PropertyValue::Integer(_) => 1,
            PropertyValue::String(value) if value.encode_utf16().count() == 1 => 3,
            PropertyValue::String(_) => 2,
            PropertyValue::Character(_) => 0,
            PropertyValue::Real(_) => 4,
            PropertyValue::Logical(_) => 5,
            PropertyValue::Object(_) => 6,
            PropertyValue::Array(_) => 7,
            PropertyValue::Null => 0,
        })
    }

    pub(crate) fn json(&self, handle: i64) -> Result<String, String> {
        if self.null_objects.contains(&handle) {
            return Ok("null".to_owned());
        }
        let object = self.get_object(handle)?;
        let mut output = String::new();
        write_json(
            &PropertyValue::Object(object.clone()),
            0,
            &mut output,
            &self.json_metadata,
            None,
        );
        Ok(output)
    }

    pub(crate) fn release(&mut self, handle: i64) -> Result<(), String> {
        if self.objects.remove(&handle).is_none() && !self.null_objects.remove(&handle) {
            return Err("endereço de objeto inválido".to_owned());
        }
        let mut shifted = handle.saturating_add(1);
        while shifted < self.next_handle {
            if let Some(object) = self.objects.remove(&shifted) {
                self.objects.insert(shifted - 1, object);
            } else if self.null_objects.remove(&shifted) {
                self.null_objects.insert(shifted - 1);
            }
            shifted += 1;
        }
        self.next_handle = self.next_handle.saturating_sub(1);
        self.prune_json_metadata();
        Ok(())
    }

    pub(crate) fn release_all(&mut self) {
        self.objects.clear();
        self.null_objects.clear();
        self.json_metadata.clear();
        self.next_handle = 0;
    }

    fn get_object(
        &self,
        handle: i64,
    ) -> Result<&Rc<RefCell<IndexMap<String, PropertyValue>>>, String> {
        if self.null_objects.contains(&handle) {
            return Err("objeto nulo".to_owned());
        }
        self.objects
            .get(&handle)
            .ok_or_else(|| "endereço de objeto inválido".to_owned())
    }

    fn value_metadata(
        &self,
        object: &Rc<RefCell<IndexMap<String, PropertyValue>>>,
        name: &str,
    ) -> Option<&JsonValueMetadata> {
        self.json_metadata
            .get(&object_key(object))
            .and_then(|metadata| metadata.properties.get(name))
    }

    fn array_value_metadata(
        &self,
        handle: i64,
        name: &str,
        index: usize,
    ) -> Option<&JsonValueMetadata> {
        let object = self.objects.get(&handle)?;
        let Some(JsonValueMetadata::Array(values)) = self.value_metadata(object, name) else {
            return None;
        };
        values.get(index)
    }

    fn prune_json_metadata(&mut self) {
        self.json_metadata
            .retain(|_, metadata| metadata.object.strong_count() > 0);
    }
}

fn missing_property(name: &str, properties: Vec<String>) -> String {
    if properties.is_empty() {
        format!("o objeto não contém a propriedade '{name}'")
    } else {
        format!(
            "o objeto não contém a propriedade '{name}'. Propriedades disponíveis: {}",
            properties.join(", ")
        )
    }
}
