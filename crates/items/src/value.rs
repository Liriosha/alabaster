use calcite_nbt::Tag;

#[derive(Clone, Debug)]
pub enum Value {
    Absent,
    Unit,
    Bool(bool),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
    Reference(u32),
    Named(String),
    Inline(Box<Value>),
    Enum(u16),
    Nbt(Tag),
    List(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Record(Vec<Value>),
    Choice(u16, Box<Value>),
    Patch(Patch),
}

#[derive(Clone, Debug, Default)]
pub struct Patch(pub Vec<(u16, Option<Value>)>);

impl PartialEq for Patch {
    fn eq(&self, other: &Patch) -> bool {
        self.same_entries(other)
    }
}

impl Patch {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn same_entries(&self, other: &Patch) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .all(|(id, value)| other.get(*id) == Some(value))
    }

    pub fn get(&self, component: u16) -> Option<&Option<Value>> {
        self.0
            .iter()
            .find(|(id, _)| *id == component)
            .map(|(_, value)| value)
    }
}

impl Value {
    pub fn field(&self, index: usize) -> &Value {
        match self {
            Value::Record(fields) => &fields[index],
            _ => &Value::Absent,
        }
    }

    pub fn is_absent(&self) -> bool {
        matches!(self, Value::Absent)
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Absent, Value::Absent) | (Value::Unit, Value::Unit) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Long(a), Value::Long(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => float_bits(*a) == float_bits(*b),
            (Value::Double(a), Value::Double(b)) => double_bits(*a) == double_bits(*b),
            (Value::String(a), Value::String(b)) | (Value::Named(a), Value::Named(b)) => a == b,
            (Value::Reference(a), Value::Reference(b)) => a == b,
            (Value::Inline(a), Value::Inline(b)) => a == b,
            (Value::Enum(a), Value::Enum(b)) => a == b,
            (Value::Nbt(a), Value::Nbt(b)) => a == b,
            (Value::List(a), Value::List(b)) | (Value::Record(a), Value::Record(b)) => a == b,
            (Value::Map(a), Value::Map(b)) => {
                a.len() == b.len() && a.iter().all(|entry| b.contains(entry))
            }
            (Value::Choice(a, x), Value::Choice(b, y)) => a == b && x == y,
            (Value::Patch(a), Value::Patch(b)) => a == b,
            _ => false,
        }
    }
}

fn float_bits(value: f32) -> u32 {
    if value.is_nan() {
        0x7FC0_0000
    } else {
        value.to_bits()
    }
}

fn double_bits(value: f64) -> u64 {
    if value.is_nan() {
        0x7FF8_0000_0000_0000
    } else {
        value.to_bits()
    }
}
