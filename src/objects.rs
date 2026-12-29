mod json;
mod xml;

use json::{
    JsonObjectMetadata, JsonOutput, JsonValueMetadata, object_key, parse_json_object, write_json,
};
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
    Utf16Character(u16),
    Utf16String(Vec<u16>),
    Object(Rc<RefCell<IndexMap<Vec<u16>, PropertyValue>>>),
    Array(Vec<PropertyValue>),
    Null,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum ObjectParseError {
    Invalid,
    Limit,
}

pub(crate) struct ObjectStore {
    objects: HashMap<i64, Rc<RefCell<IndexMap<Vec<u16>, PropertyValue>>>>,
    null_objects: HashSet<i64>,
    json_metadata: HashMap<usize, JsonObjectMetadata>,
    next_handle: i64,
    values_used: usize,
    value_limit: usize,
}

impl ObjectStore {
    pub(crate) fn new(value_limit: usize) -> Self {
        Self {
            objects: HashMap::new(),
            null_objects: HashSet::new(),
            json_metadata: HashMap::new(),
            next_handle: 0,
            values_used: 0,
            value_limit,
        }
    }

    fn reserve_handle(&mut self, values: usize) -> Result<i64, String> {
        if self.objects.len().saturating_add(self.null_objects.len()) >= self.value_limit
            || values > self.value_limit.saturating_sub(self.values_used)
        {
            return Err("limite de valores do objeto excedido".into());
        }
        let handle = self.next_handle;
        self.next_handle = handle.checked_add(1).ok_or("limite de objetos excedido")?;
        self.values_used += values;
        Ok(handle)
    }

    pub(crate) fn create(&mut self) -> Result<i64, String> {
        self.insert(IndexMap::new())
    }

    pub(crate) fn create_json(&mut self, json: &str, maximum_values: usize) -> Result<i64, String> {
        let remaining = maximum_values.min(self.value_limit.saturating_sub(self.values_used));
        match parse_json_object(json, remaining) {
            Ok(Some((object, root_metadata, nested_metadata))) => {
                self.insert_json(object, root_metadata, nested_metadata)
            }
            Ok(None) => self.insert_null(),
            Err(ObjectParseError::Invalid) => self.insert(IndexMap::new()),
            Err(ObjectParseError::Limit) => Err("limite de valores do objeto excedido".into()),
        }
    }

    pub(crate) fn create_xml(&mut self, xml: &str, maximum_values: usize) -> Result<i64, String> {
        let remaining = maximum_values.min(self.value_limit.saturating_sub(self.values_used));
        match parse_xml_object(xml, remaining) {
            Ok(object) => self.insert(object),
            Err(ObjectParseError::Invalid) => self.insert(IndexMap::new()),
            Err(ObjectParseError::Limit) => Err("limite de valores do objeto excedido".into()),
        }
    }

    fn insert(&mut self, object: IndexMap<Vec<u16>, PropertyValue>) -> Result<i64, String> {
        self.insert_shared(Rc::new(RefCell::new(object)))
    }

    fn insert_null(&mut self) -> Result<i64, String> {
        let handle = self.reserve_handle(1)?;
        self.null_objects.insert(handle);
        Ok(handle)
    }

    fn insert_json(
        &mut self,
        object: IndexMap<Vec<u16>, PropertyValue>,
        root_metadata: HashMap<Vec<u16>, JsonValueMetadata>,
        mut nested_metadata: HashMap<usize, JsonObjectMetadata>,
    ) -> Result<i64, String> {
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
        let handle = self.insert_shared(object)?;
        self.json_metadata.extend(nested_metadata);
        self.prune_json_metadata();
        Ok(handle)
    }

    fn insert_shared(
        &mut self,
        object: Rc<RefCell<IndexMap<Vec<u16>, PropertyValue>>>,
    ) -> Result<i64, String> {
        let values = object_values(&object, &mut HashSet::new());
        let handle = self.reserve_handle(values)?;
        self.objects.insert(handle, object);
        Ok(handle)
    }

    fn count_values(&self) -> usize {
        let mut seen = HashSet::new();
        self.objects
            .values()
            .fold(self.null_objects.len(), |count, object| {
                count.saturating_add(object_values(object, &mut seen))
            })
    }

    pub(crate) fn set(
        &mut self,
        handle: i64,
        name: &[u16],
        value: PropertyValue,
    ) -> Result<(), String> {
        let object = self.get_object(handle)?.clone();
        let mut has_object = false;
        let new_values =
            nested_values(&value, &mut HashSet::new(), &mut has_object).saturating_add(1);
        let old_values = object.borrow().get(name).map_or(0, |old| {
            nested_values(old, &mut HashSet::new(), &mut has_object).saturating_add(1)
        });
        let next_values = self
            .values_used
            .saturating_sub(old_values)
            .saturating_add(new_values);
        if !has_object && next_values > self.value_limit {
            return Err("limite de valores do objeto excedido".into());
        }
        let old = object.borrow_mut().insert(name.to_vec(), value);
        if has_object {
            let count = self.count_values();
            if count > self.value_limit {
                let mut properties = object.borrow_mut();
                if let Some(old) = old {
                    properties.insert(name.to_vec(), old);
                } else {
                    properties.shift_remove(name);
                }
                return Err("limite de valores do objeto excedido".into());
            }
            self.values_used = count;
        } else {
            self.values_used = next_values;
        }
        let key = object_key(&object);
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

    pub(crate) fn get(&self, handle: i64, name: &[u16]) -> Result<PropertyValue, String> {
        let object = self.get_object(handle)?;
        let property = object.borrow().get(name).cloned().ok_or_else(|| {
            missing_property(name, object.borrow().keys().cloned().collect::<Vec<_>>())
        })?;
        if matches!(
            property,
            PropertyValue::Character(_) | PropertyValue::Utf16Character(_)
        ) || matches!(
            self.value_metadata(object, name),
            Some(JsonValueMetadata::LongInteger | JsonValueMetadata::BigInteger(_))
        ) {
            return Err(format!(
                "tipo da propriedade não corresponde a '{}'",
                String::from_utf16_lossy(name)
            ));
        }
        Ok(property)
    }

    pub(crate) fn get_from_array(
        &self,
        handle: i64,
        name: &[u16],
        index: usize,
    ) -> Result<PropertyValue, String> {
        let property = self.get(handle, name)?;
        let PropertyValue::Array(values) = property else {
            return Err(format!(
                "a propriedade '{}' não é um vetor",
                String::from_utf16_lossy(name)
            ));
        };
        let value = values.get(index).cloned().ok_or_else(|| {
            format!(
                "índice {index} inválido para o vetor da propriedade '{}'",
                String::from_utf16_lossy(name)
            )
        })?;
        if matches!(
            value,
            PropertyValue::Character(_) | PropertyValue::Utf16Character(_)
        ) || matches!(
            self.array_value_metadata(handle, name, index),
            Some(JsonValueMetadata::LongInteger | JsonValueMetadata::BigInteger(_))
        ) {
            return Err(format!(
                "tipo do elemento do vetor não corresponde à propriedade '{}'",
                String::from_utf16_lossy(name)
            ));
        }
        Ok(value)
    }

    pub(crate) fn array_len(&self, handle: i64, name: &[u16]) -> Result<usize, String> {
        match self.get(handle, name)? {
            PropertyValue::Array(values) => Ok(values.len()),
            _ => Err(format!(
                "a propriedade '{}' não é um vetor",
                String::from_utf16_lossy(name)
            )),
        }
    }

    pub(crate) fn nested_object(&mut self, value: PropertyValue) -> Result<i64, String> {
        let PropertyValue::Object(object) = value else {
            return Err("o tipo da propriedade não é objeto".to_owned());
        };
        // A new handle shares the existing object and must also be bounded.
        let handle = self.reserve_handle(0)?;
        self.objects.insert(handle, object);
        Ok(handle)
    }

    pub(crate) fn contains(&self, handle: i64, name: &[u16]) -> Result<bool, String> {
        Ok(self.get_object(handle)?.borrow().contains_key(name))
    }

    pub(crate) fn type_code(&self, handle: i64, name: &[u16]) -> Result<i64, String> {
        let object = self.get_object(handle)?;
        let value = object.borrow().get(name).cloned().ok_or_else(|| {
            missing_property(name, object.borrow().keys().cloned().collect::<Vec<_>>())
        })?;
        if matches!(
            value,
            PropertyValue::Character(_) | PropertyValue::Utf16Character(_)
        ) || matches!(
            self.value_metadata(object, name),
            Some(JsonValueMetadata::LongInteger | JsonValueMetadata::BigInteger(_))
        ) {
            return Ok(0);
        }
        Ok(match value {
            PropertyValue::Integer(_) => 1,
            PropertyValue::String(value) if value.encode_utf16().count() == 1 => 3,
            PropertyValue::String(_) => 2,
            PropertyValue::Character(_) | PropertyValue::Utf16Character(_) => 0,
            PropertyValue::Utf16String(value) if value.len() == 1 => 3,
            PropertyValue::Utf16String(_) => 2,
            PropertyValue::Real(_) => 4,
            PropertyValue::Logical(_) => 5,
            PropertyValue::Object(_) => 6,
            PropertyValue::Array(_) => 7,
            PropertyValue::Null => 0,
        })
    }

    pub(crate) fn json(&self, handle: i64, maximum_bytes: usize) -> Result<String, String> {
        if self.null_objects.contains(&handle) {
            return if maximum_bytes >= 4 {
                Ok("null".to_owned())
            } else {
                Err(format!("texto excede o limite de {maximum_bytes} bytes"))
            };
        }
        let object = self.get_object(handle)?;
        validate_json_value(
            &PropertyValue::Object(object.clone()),
            &mut HashSet::new(),
            0,
        )?;
        let mut output = JsonOutput::new(maximum_bytes);
        write_json(
            &PropertyValue::Object(object.clone()),
            0,
            &mut output,
            &self.json_metadata,
            None,
        );
        output
            .finish()
            .ok_or_else(|| format!("texto excede o limite de {maximum_bytes} bytes"))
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
        self.values_used = self.count_values();
        self.prune_json_metadata();
        Ok(())
    }

    pub(crate) fn release_all(&mut self) {
        self.objects.clear();
        self.null_objects.clear();
        self.json_metadata.clear();
        self.next_handle = 0;
        self.values_used = 0;
    }

    fn get_object(
        &self,
        handle: i64,
    ) -> Result<&Rc<RefCell<IndexMap<Vec<u16>, PropertyValue>>>, String> {
        if self.null_objects.contains(&handle) {
            return Err("objeto nulo".to_owned());
        }
        self.objects
            .get(&handle)
            .ok_or_else(|| "endereço de objeto inválido".to_owned())
    }

    fn value_metadata(
        &self,
        object: &Rc<RefCell<IndexMap<Vec<u16>, PropertyValue>>>,
        name: &[u16],
    ) -> Option<&JsonValueMetadata> {
        self.json_metadata
            .get(&object_key(object))
            .and_then(|metadata| metadata.properties.get(name))
    }

    fn array_value_metadata(
        &self,
        handle: i64,
        name: &[u16],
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

fn object_values(
    object: &Rc<RefCell<IndexMap<Vec<u16>, PropertyValue>>>,
    seen: &mut HashSet<usize>,
) -> usize {
    if !seen.insert(object_key(object)) {
        return 0;
    }
    let object = object.borrow();
    object
        .values()
        .fold(1_usize.saturating_add(object.len()), |count, value| {
            count.saturating_add(nested_values(value, seen, &mut false))
        })
}

fn nested_values(value: &PropertyValue, seen: &mut HashSet<usize>, has_object: &mut bool) -> usize {
    match value {
        PropertyValue::Object(object) => {
            *has_object = true;
            object_values(object, seen)
        }
        PropertyValue::Array(values) => values.iter().fold(values.len(), |count, value| {
            count.saturating_add(nested_values(value, seen, has_object))
        }),
        _ => 0,
    }
}

fn missing_property(name: &[u16], properties: Vec<Vec<u16>>) -> String {
    let name = String::from_utf16_lossy(name);
    if properties.is_empty() {
        format!("o objeto não contém a propriedade '{name}'")
    } else {
        let properties = properties
            .iter()
            .map(|key| String::from_utf16_lossy(key))
            .collect::<Vec<_>>();
        format!(
            "o objeto não contém a propriedade '{name}'. Propriedades disponíveis: {}",
            properties.join(", ")
        )
    }
}

fn validate_json_value(
    value: &PropertyValue,
    visiting: &mut HashSet<usize>,
    depth: usize,
) -> Result<(), String> {
    if depth > 256 {
        return Err("objeto excede a profundidade máxima de JSON".into());
    }
    match value {
        PropertyValue::Object(object) => {
            let key = object_key(object);
            if !visiting.insert(key) {
                return Err("JSON não aceita referências circulares".into());
            }
            let result = object
                .borrow()
                .values()
                .try_for_each(|value| validate_json_value(value, visiting, depth + 1));
            visiting.remove(&key);
            result
        }
        PropertyValue::Array(values) => values
            .iter()
            .try_for_each(|value| validate_json_value(value, visiting, depth + 1)),
        _ => Ok(()),
    }
}
