use super::{DeclarationAccess, FactAccess, ScopeAccess};
use crate::core::FieldLabel;
use crate::types::forms::{CalleeTexts, ReferenceLayers};
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};
use crate::types::written_parameters::WrittenExtent;

struct FieldCallee<'e> {
    owner: &'e TypedExpr,
    label: &'e FieldLabel,
}

impl FieldCallee<'_> {
    fn written_parameter<C>(&self, context: &C, position: usize) -> WrittenExtent
    where
        C: DeclarationAccess + ReferenceLayers,
    {
        let Type::Named(owner, _) = context.referent(&self.owner.ty) else {
            return WrittenExtent::Nowhere;
        };
        let definition = context.declarations().types().structs.get(owner);
        definition
            .and_then(|definition| definition.field(&self.label.name))
            .map_or(WrittenExtent::Nowhere, |declared| {
                WrittenExtent::of_declared_parameter(declared, position)
            })
    }
}

impl<C> CalleeTexts for C
where
    C: ScopeAccess + FactAccess + DeclarationAccess + ReferenceLayers,
{
    fn written_parameter(&self, callee: &TypedExpr, position: usize) -> WrittenExtent {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                let written = &self.collected().checking_facts.written_parameters;
                written.extent_at(*function, position)
            }
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.scope().locals().written_types().extent_of(*local)
            }
            TypedExprKind::Fn(lambda) => {
                let parameter = lambda.params[position].binding;
                self.scope().locals().written_types().extent_of(parameter)
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                FieldCallee { owner, label }.written_parameter(self, position)
            }
            _ => WrittenExtent::Nowhere,
        }
    }

    fn annotates_function(&self, callee: &TypedExpr, position: usize) -> bool {
        let written = &self.collected().checking_facts.written_parameters;
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(function, _))
            if written.annotates_function_at(function, position))
    }
}
