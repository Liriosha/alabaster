use calcite_nbt::Tag;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Unit,
    Bool(bool),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
    Text(Tag),
    Reference(String),
    Inline(Box<Value>),
    TagSet(String),
    Direct(Vec<Value>),
    List(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Record(Vec<Option<Value>>),
    First(Box<Value>),
    Second(Box<Value>),
    Case(u16, Box<Value>),
    Nbt(Tag),
}

impl Value {
    pub fn field(&self, index: usize) -> Option<&Value> {
        match self {
            Value::Record(fields) => fields.get(index).and_then(Option::as_ref),
            _ => None,
        }
    }

    pub fn at(&self, index: usize) -> &Value {
        self.field(index)
            .unwrap_or_else(|| panic!("field {index} is missing from {self:?}"))
    }

    pub fn int(&self) -> i32 {
        match self {
            Value::Int(value) => *value,
            other => panic!("{other:?} is not an int"),
        }
    }

    pub fn long(&self) -> i64 {
        match self {
            Value::Long(value) => *value,
            other => panic!("{other:?} is not a long"),
        }
    }

    pub fn float(&self) -> f32 {
        match self {
            Value::Float(value) => *value,
            other => panic!("{other:?} is not a float"),
        }
    }

    pub fn double(&self) -> f64 {
        match self {
            Value::Double(value) => *value,
            other => panic!("{other:?} is not a double"),
        }
    }

    pub fn boolean(&self) -> bool {
        match self {
            Value::Bool(value) => *value,
            other => panic!("{other:?} is not a boolean"),
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Value::String(text) | Value::Reference(text) => text,
            other => panic!("{other:?} is not a string"),
        }
    }

    pub fn nbt(&self) -> &Tag {
        match self {
            Value::Text(tag) | Value::Nbt(tag) => tag,
            other => panic!("{other:?} is not NBT"),
        }
    }

    pub fn items(&self) -> &[Value] {
        match self {
            Value::List(items) | Value::Direct(items) => items,
            other => panic!("{other:?} is not a list"),
        }
    }

    pub fn case(&self) -> (u16, &Value) {
        match self {
            Value::Case(index, body) => (*index, body),
            other => panic!("{other:?} is not a dispatched value"),
        }
    }
}
