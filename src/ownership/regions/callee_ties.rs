use super::parameter_ties::ParameterTies;
use super::store::Store;
use super::stored_arguments::StoredArguments;
use crate::core::BindingId;
use crate::types::{PositionTie, TemplateTies, Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct CalleeTies<'c> {
    ties: &'c dyn ParameterTies,
    callee: &'c TypedExpr,
    known_function: Option<BindingId>,
}

impl<'c> CalleeTies<'c> {
    pub(super) fn of(ties: &'c dyn ParameterTies, callee: &'c TypedExpr) -> Self {
        let known_function = match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) if ties.know(function) => {
                Some(function)
            }
            _ => None,
        };
        Self {
            ties,
            callee,
            known_function,
        }
    }

    pub(super) fn may_return(&self, position: usize) -> bool {
        self.known_function
            .is_none_or(|function| self.ties.may_return(function, position))
    }

    pub(super) fn lends_content_alone(&self, position: usize) -> bool {
        match self.known_function {
            Some(function) => self.ties.lends_content_alone(function, position),
            None => self.holds_beneath_a_reference(position),
        }
    }

    pub(super) fn layers_taken_off(&self, position: usize, argument: &Type) -> usize {
        let parameters = self.callee.ty.parameters().unwrap_or_default();
        let taken = (parameters.get(position)).map_or(0, Type::depth_of_references_and_muts);
        (argument.depth_of_references_and_muts() + 1).saturating_sub(taken)
    }

    fn holds_beneath_a_reference(&self, position: usize) -> bool {
        let templates = &self.ties.program().templates.borrows;
        let tie = |ties: Option<&TemplateTies>| ties.and_then(|ties| ties.tie_at(position));
        templates.read_template(self.callee, None, |_, ties| tie(ties))
            == Some(PositionTie::HeldBeneath)
    }

    pub(super) fn stores(&self) -> Vec<Store> {
        match self.known_function {
            Some(function) => self.ties.stores_of(function),
            None => {
                StoredArguments::of_callee(&self.callee.ty).in_borrowing_places(self.ties.program())
            }
        }
    }
}
