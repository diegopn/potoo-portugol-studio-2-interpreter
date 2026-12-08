use super::*;

pub(super) const MAX_CALL_DEPTH: usize = 32;
pub(super) const MAX_ARRAY_DIMENSIONS: usize = 16;
pub(super) const MAX_HTTP_RESPONSE_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone, Debug)]
pub(super) struct CustomHttpRequest {
    pub(super) url: String,
    pub(super) headers: Vec<(String, String)>,
    pub(super) body: Vec<u8>,
}

#[derive(Clone, Debug)]
pub(super) enum Value {
    Integer(i64),
    Real(f64),
    Logical(bool),
    Character(char),
    String(String),
    Array(Rc<RefCell<Vec<Rc<RefCell<Value>>>>>),
    Null,
}

impl Value {
    pub(in crate::interpreter) fn default_for(ty: Type) -> Self {
        match ty {
            Type::Integer => Self::Integer(0),
            Type::Real => Self::Real(0.0),
            Type::Logical => Self::Logical(false),
            Type::Character => Self::Character('\0'),
            Type::String => Self::String(String::new()),
            Type::Void => Self::Null,
        }
    }

    pub(in crate::interpreter) fn type_name(&self) -> &'static str {
        match self {
            Self::Integer(_) => "inteiro",
            Self::Real(_) => "real",
            Self::Logical(_) => "logico",
            Self::Character(_) => "caracter",
            Self::String(_) => "cadeia",
            Self::Array(_) => "vetor",
            Self::Null => "vazio",
        }
    }

    pub(in crate::interpreter) fn as_number(
        &self,
        expression: &Expression,
    ) -> Result<f64, Diagnostic> {
        match self {
            Self::Integer(value) => Ok(*value as f64),
            Self::Real(value) => Ok(*value),
            value => Err(runtime_error(
                expression,
                format!("esperado um número, recebido {}", value.type_name()),
            )),
        }
    }

    pub(in crate::interpreter) fn as_integer(
        &self,
        expression: &Expression,
    ) -> Result<i64, Diagnostic> {
        match self {
            Self::Integer(value) => Ok(*value),
            value => Err(runtime_error(
                expression,
                format!("esperado um inteiro, recebido {}", value.type_name()),
            )),
        }
    }

    pub(in crate::interpreter) fn as_logical(
        &self,
        expression: &Expression,
    ) -> Result<bool, Diagnostic> {
        match self {
            Self::Logical(value) => Ok(*value),
            value => Err(runtime_error(
                expression,
                format!("esperado um valor lógico, recebido {}", value.type_name()),
            )),
        }
    }

    pub(in crate::interpreter) fn to_text(&self) -> String {
        match self {
            Self::Integer(value) => value.to_string(),
            Self::Real(value) => java_double_to_string(*value),
            Self::Logical(true) => "verdadeiro".to_owned(),
            Self::Logical(false) => "falso".to_owned(),
            Self::Character(value) => value.to_string(),
            Self::String(value) => value.clone(),
            Self::Array(_) => "[vetor]".to_owned(),
            Self::Null => String::new(),
        }
    }

    pub(in crate::interpreter) fn matches_type(&self, ty: Type) -> bool {
        matches!(
            (self, ty),
            (Self::Integer(_), Type::Integer)
                | (Self::Real(_), Type::Real)
                | (Self::Integer(_), Type::Real)
                | (Self::Logical(_), Type::Logical)
                | (Self::Character(_), Type::Character)
                | (Self::String(_), Type::String)
        )
    }

    pub(in crate::interpreter) fn coerce_to(
        self,
        ty: Type,
        expression: &Expression,
    ) -> Result<Self, Diagnostic> {
        match (self, ty) {
            (Self::Integer(value), Type::Real) => Ok(Self::Real(value as f64)),
            (value, ty) if value.matches_type(ty) => Ok(value),
            (value, ty) => Err(runtime_error(
                expression,
                format!(
                    "não é possível atribuir {} a uma variável do tipo {}",
                    value.type_name(),
                    type_name(ty)
                ),
            )),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Binding {
    pub(super) ty: Type,
    pub(super) dimensions: usize,
    pub(super) is_constant: bool,
    pub(super) value: Rc<RefCell<Value>>,
}

#[derive(Clone, Debug)]
pub(super) struct PreparedTarget {
    pub(super) value: Rc<RefCell<Value>>,
    pub(super) ty: Type,
    pub(super) dimensions: usize,
    pub(super) is_constant: bool,
}

#[derive(Clone, Debug)]
pub(super) enum PreparedArgument {
    Value {
        value: Value,
        ty: Type,
        dimensions: usize,
    },
    Reference {
        value: Rc<RefCell<Value>>,
        ty: Type,
        dimensions: usize,
    },
}

#[derive(Clone, Debug)]
pub(super) enum Flow {
    Normal,
    Return(Value),
    Break,
    Stop,
}

pub(crate) struct Interpreter<'a> {
    pub(super) libraries: Vec<Library>,
    pub(super) functions: HashMap<String, Vec<Rc<Function>>>,
    pub(super) global_statements: Vec<Statement>,
    pub(super) scopes: Vec<HashMap<String, Binding>>,
    pub(super) function_scope_indices: Vec<usize>,
    pub(super) io: &'a mut dyn RuntimeIo,
    pub(super) steps: u64,
    pub(super) step_limit: u64,
    pub(super) output_bytes: usize,
    pub(super) output_limit: usize,
    pub(super) string_limit: usize,
    pub(super) wait_limit_millis: u64,
    pub(super) wait_millis_used: u64,
    pub(super) array_elements_allocated: usize,
    pub(super) array_element_limit: usize,
    pub(super) call_depth: usize,
    pub(super) util_start_time: SystemTime,
    pub(super) random_state: u64,
    pub(super) objects: ObjectStore,
    pub(super) internet_timeout_millis: u64,
    pub(super) custom_http_request: Option<CustomHttpRequest>,
    pub(super) step_next: bool,
    pub(super) stopped: bool,
}
