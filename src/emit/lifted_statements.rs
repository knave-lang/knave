use super::fragment::Code;
use crate::types::{TypedBinder, TypedExpr};

pub trait LiftedStatements {
    fn lifted_value(&mut self, value: &TypedExpr) -> Code;

    fn local_binding(&mut self, binder: &TypedBinder) -> String;
}
