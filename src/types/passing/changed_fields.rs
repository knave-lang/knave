use super::shared_group::SharedGroup;
use crate::types::forms::{ChangedParameters, PlaceReads, ShallowResolution, UnknownResolution};
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub(in crate::types) struct ChangedFields<'c, 'e, C> {
    context: &'c C,
    callee: Option<&'e TypedExpr>,
}

impl<'c, 'e, C> ChangedFields<'c, 'e, C>
where
    C: ChangedParameters + PlaceReads + ShallowResolution + UnknownResolution,
{
    pub(in crate::types) fn new(context: &'c C, callee: Option<&'e TypedExpr>) -> Self {
        Self { context, callee }
    }

    pub(in crate::types) fn type_changed_in(
        &self,
        group: &SharedGroup,
        arguments: &[TypedArgument],
    ) -> Option<Type> {
        group
            .positions()
            .find_map(|position| self.type_changed_at(position, &arguments[position].value))
    }

    pub(in crate::types) fn type_changed_at(
        &self,
        position: usize,
        value: &TypedExpr,
    ) -> Option<Type> {
        (Self::reads_a_field(value) && self.is_changed_at(position))
            .then(|| self.type_behind_a_borrowed_read(value))
            .flatten()
    }

    pub(in crate::types) fn type_copied_from(
        &self,
        value: &TypedExpr,
        changed: &Type,
    ) -> Option<Type> {
        let Type::Ref(_, referent) = self.context.resolve(&value.ty) else {
            return None;
        };
        let is_open = matches!(*referent, Type::Var(_));
        if is_open || *referent == self.context.resolve(changed) {
            return Some(*referent);
        }
        self.type_behind_a_borrowed_read(value)
    }

    fn type_behind_a_borrowed_read(&self, value: &TypedExpr) -> Option<Type> {
        if !Self::reads_a_field(value) || !matches!(self.context.shallow(&value.ty), Type::Ref(..))
        {
            return None;
        }
        Some(self.context.changed_type(value)).filter(|field| !field.is_reference())
    }

    fn reads_a_field(value: &TypedExpr) -> bool {
        matches!(
            value.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(..))
        ) && value.is_place()
    }

    fn is_changed_at(&self, position: usize) -> bool {
        matches!(
            self.callee.map(|callee| &callee.kind),
            Some(TypedExprKind::Leaf(TypedLeaf::Global(function, _)))
                if self.context.changes_parameter_at(*function, position)
        )
    }
}
