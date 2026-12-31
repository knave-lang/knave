use super::fragment::Code;
use super::nested_function::NestedFunction;
use crate::types::{TypedBinder, TypedLambda};

pub(super) trait TiedLetWriter {
    fn annotated_binding(&mut self, binder: &TypedBinder) -> String;

    fn helper_name(&mut self, binder: &TypedBinder) -> String;

    fn untyped_closure(&mut self, lambda: &TypedLambda) -> Code;

    fn nested_function(&mut self, binder: &TypedBinder, lambda: &TypedLambda) -> NestedFunction;
}
