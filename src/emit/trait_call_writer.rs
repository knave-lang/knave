use super::argument_role::ArgumentRole;
use super::argument_writer::ArgumentWriter;
use super::fragment::Code;
use super::type_context::TypeContext;
use crate::types::{Type, TypedArgument, TypedExpr};

pub(super) trait TraitCallWriter: ArgumentWriter {
    fn indexes_in_place(&self, value: &TypedExpr) -> bool;

    fn receiver_place(&mut self, value: &TypedExpr) -> Code;

    fn trait_call_argument(
        &mut self,
        argument: &TypedArgument,
        context: TypeContext,
        role: ArgumentRole,
    ) -> Code;

    fn implementation_path(&self, implementor: &Type, trait_path: &str) -> String;
}
