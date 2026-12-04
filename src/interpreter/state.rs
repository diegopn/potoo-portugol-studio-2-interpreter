const MAX_CALL_DEPTH: usize = 32;
const MAX_ARRAY_DIMENSIONS: usize = 16;
const MAX_HTTP_RESPONSE_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone, Debug)]
struct CustomHttpRequest {
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

#[derive(Clone, Debug)]
enum Value {
    Integer(i64),
    Real(f64),
    Logical(bool),
    Character(char),
    String(String),
    Array(Rc<RefCell<Vec<Rc<RefCell<Value>>>>>),
    Null,
}

impl Value {
    fn default_for(ty: Type) -> Self {
        match ty {
            Type::Integer => Self::Integer(0),
            Type::Real => Self::Real(0.0),
            Type::Logical => Self::Logical(false),
            Type::Character => Self::Character('\0'),
            Type::String => Self::String(String::new()),
            Type::Void => Self::Null,
        }
    }

    fn type_name(&self) -> &'static str {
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

    fn as_number(&self, expression: &Expression) -> Result<f64, Diagnostic> {
        match self {
            Self::Integer(value) => Ok(*value as f64),
            Self::Real(value) => Ok(*value),
            value => Err(runtime_error(
                expression,
                format!("esperado um número, recebido {}", value.type_name()),
            )),
        }
    }

    fn as_integer(&self, expression: &Expression) -> Result<i64, Diagnostic> {
        match self {
            Self::Integer(value) => Ok(*value),
            value => Err(runtime_error(
                expression,
                format!("esperado um inteiro, recebido {}", value.type_name()),
            )),
        }
    }

    fn as_logical(&self, expression: &Expression) -> Result<bool, Diagnostic> {
        match self {
            Self::Logical(value) => Ok(*value),
            value => Err(runtime_error(
                expression,
                format!("esperado um valor lógico, recebido {}", value.type_name()),
            )),
        }
    }

    fn to_text(&self) -> String {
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

    fn matches_type(&self, ty: Type) -> bool {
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

    fn coerce_to(self, ty: Type, expression: &Expression) -> Result<Self, Diagnostic> {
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
struct Binding {
    ty: Type,
    dimensions: usize,
    is_constant: bool,
    value: Rc<RefCell<Value>>,
}

#[derive(Clone, Debug)]
struct PreparedTarget {
    value: Rc<RefCell<Value>>,
    ty: Type,
    dimensions: usize,
    is_constant: bool,
}

#[derive(Clone, Debug)]
enum PreparedArgument {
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
enum Flow {
    Normal,
    Return(Value),
    Break,
    Stop,
}

pub struct Interpreter<'a> {
    libraries: Vec<Library>,
    functions: HashMap<String, Vec<Function>>,
    global_statements: Vec<Statement>,
    scopes: Vec<HashMap<String, Binding>>,
    function_scope_indices: Vec<usize>,
    io: &'a mut dyn RuntimeIo,
    steps: u64,
    step_limit: u64,
    output_bytes: usize,
    output_limit: usize,
    string_limit: usize,
    wait_limit_millis: u64,
    wait_millis_used: u64,
    array_elements_allocated: usize,
    array_element_limit: usize,
    call_depth: usize,
    util_start_time: SystemTime,
    random_state: u64,
    objects: ObjectStore,
    internet_timeout_millis: u64,
    custom_http_request: Option<CustomHttpRequest>,
    step_next: bool,
    stopped: bool,
}
