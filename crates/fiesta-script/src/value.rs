//! Lua values and tables for the small 5.2 VM.
//!
//! Everything here is pure Rust. `Value` is `Hash + Eq` so it can be a table
//! key; the number wrapper canonicalises `-0.0`/`NaN` to keep that contract.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use crate::ScriptError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TableId(pub usize);

#[derive(Clone, Copy, Debug)]
pub struct Number(f64);

impl Number {
    pub fn new(value: f64) -> Self {
        if value == 0.0 || value.is_nan() {
            Self(0.0)
        } else {
            Self(value)
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

impl From<f64> for Number {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for Number {}

impl Hash for Number {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NativeFn {
    /// A global name resolved through `_ENV`; dispatched to `ScriptHost`.
    Name(String),
    /// A permissive placeholder used by the stub host in S1.
    Stub,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(Number),
    Str(String),
    Table(TableId),
    Native(NativeFn),
    /// Index into the VM's flattened prototype list.
    Function(usize),
    Stub,
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}

impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Self::Number(Number::new(v))
    }
}

impl From<String> for Value {
    fn from(v: String) -> Self {
        Self::Str(v)
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Self::Str(v.to_owned())
    }
}

impl Value {
    /// Lua truth: only `nil` and `false` are false.
    pub fn truthy(&self) -> bool {
        !matches!(self, Self::Nil | Self::Bool(false))
    }

    /// Numeric strings are coerced by Lua's arithmetic opcodes.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(n.get()),
            Self::Str(s) => s.parse::<f64>().ok(),
            // S1 only: placeholder values behave as 0 so numeric loops with
            // stub-host results stay bounded. S2 removes this leniency.
            Self::Stub => Some(0.0),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Table {
    pub array: Vec<Value>,
    pub map: HashMap<Value, Value>,
    /// S1 stub tables answer a missing string key with a callable name instead
    /// of `nil`, so scripts can run against a stub host. S2 replaces this with
    /// real host functions.
    pub stub_get: bool,
}

impl Table {
    pub fn new(stub_get: bool) -> Self {
        Self {
            array: Vec::new(),
            map: HashMap::new(),
            stub_get,
        }
    }

    fn array_index(key: &Value) -> Option<usize> {
        match key {
            Value::Number(n) => {
                let v = n.get();
                if v >= 1.0 && v.fract() == 0.0 && v <= usize::MAX as f64 {
                    Some(v as usize - 1)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn get(&self, key: &Value) -> Option<Value> {
        if let Some(index) = Self::array_index(key) {
            if let Some(value) = self.array.get(index) {
                return Some(value.clone());
            }
        }
        match self.map.get(key) {
            Some(value) => Some(value.clone()),
            None if self.stub_get => match key {
                Value::Str(name) => Some(Value::Native(NativeFn::Name(name.clone()))),
                _ => Some(Value::Stub),
            },
            None => None,
        }
    }

    pub fn set(&mut self, key: Value, value: Value) -> Result<(), ScriptError> {
        if key == Value::Nil {
            return Err(ScriptError::InvalidTableKey);
        }
        if let Some(index) = Self::array_index(&key) {
            if index < self.array.len() {
                self.array[index] = value;
            } else {
                self.array.resize(index + 1, Value::Nil);
                self.array[index] = value;
            }
            return Ok(());
        }
        self.map.insert(key, value);
        Ok(())
    }

    pub fn len(&self) -> f64 {
        self.array.len() as f64
    }
}

#[derive(Clone, Debug, Default)]
pub struct TableStore {
    tables: Vec<Table>,
}

impl TableStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, table: Table) -> TableId {
        let id = TableId(self.tables.len());
        self.tables.push(table);
        id
    }

    pub fn get(&self, TableId(id): TableId) -> &Table {
        &self.tables[id]
    }

    pub fn get_mut(&mut self, TableId(id): TableId) -> &mut Table {
        &mut self.tables[id]
    }
}
