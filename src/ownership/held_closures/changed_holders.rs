use super::call_signatures::CallSignatures;
use super::closure_values::ClosureValues;
use super::held_type_arguments::HeldTypeArguments;
use super::holder_parts::HolderParts;
use crate::core::BindingId;
use crate::types::{Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub(in crate::ownership) struct ChangedHolders<'k> {
    closures: ClosureValues<'k>,
    signatures: &'k CallSignatures<'k>,
    parts: HolderParts<'k>,
}

impl<'k> ChangedHolders<'k> {
    pub(in crate::ownership) fn new(
        closures: ClosureValues<'k>,
        signatures: &'k CallSignatures<'k>,
        parts: HolderParts<'k>,
    ) -> Self {
        Self {
            closures,
            signatures,
            parts,
        }
    }

    pub(in crate::ownership) fn by_call(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Vec<(BindingId, Type)> {
        if !(arguments.iter()).any(|argument| argument.value.ty.holds_function()) {
            return Vec::new();
        }
        let signature = self.signatures.signature(callee);
        let Some(parameters) = signature.as_deref().and_then(Type::parameters) else {
            return Vec::new();
        };
        let held_type = |argument: &TypedExpr| self.closures.held_type(argument);
        let bound = HeldTypeArguments::given(parameters, arguments, held_type);
        (parameters.iter().zip(arguments))
            .filter(|(parameter, _)| matches!(parameter, Type::Mut(..)))
            .filter_map(|(parameter, argument)| {
                let mut held = held_type(&argument.value)?;
                bound.raise_in(&mut held, parameter);
                self.changed_root(&argument.value, held)
            })
            .collect()
    }

    fn changed_root(&self, place: &TypedExpr, held: Type) -> Option<(BindingId, Type)> {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some((*binding, held)),
            TypedExprKind::Borrow(_, lent) => self.changed_root(lent, held),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let mut changed = self.closures.ty(owner);
                (self.parts).raise_from_field(&mut changed, label, &held);
                self.changed_root(owner, changed)
            }
            _ => None,
        }
    }
}
