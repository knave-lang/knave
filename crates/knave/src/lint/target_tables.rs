use crate::interpret::Value;

pub enum TargetTables {
    Definition(Value),
    Module { facts: Value, source: Option<Value> },
}
