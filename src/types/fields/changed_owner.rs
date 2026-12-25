use super::field_changes::FieldChanges;
use crate::core::BindingId;
use crate::types::passing::PassedCall;
use crate::types::typed::{TypedExpr, TypedExprKind};

pub(super) struct ChangedOwner<'r> {
    changes: FieldChanges<'r>,
    root: BindingId,
}

impl<'r> ChangedOwner<'r> {
    pub(super) fn new(changes: FieldChanges<'r>, root: BindingId) -> Self {
        Self { changes, root }
    }

    pub(super) fn is(&self, binding: BindingId) -> bool {
        self.root == binding
    }

    pub(super) fn is_read_in(&self, expr: &TypedExpr) -> bool {
        expr.mentions_local(self.root)
    }

    pub(super) fn is_changed_in(&self, expr: &TypedExpr) -> bool {
        self.changes.changed_roots(expr).contains(&self.root)
    }

    pub(super) fn is_changed_by(&self, place: &TypedExpr) -> bool {
        self.changes.reads_owner(place) && place.place_root() == Some(self.root)
    }

    pub(super) fn is_changed_through(&self, call: PassedCall) -> bool {
        (FieldChanges::changed_arguments(call).into_iter())
            .any(|(_, place)| self.is_changed_by(place))
    }

    pub(super) fn arguments_lending_a_change(&self, call: PassedCall) -> Vec<usize> {
        let is_field = |place: &TypedExpr| matches!(place.kind, TypedExprKind::Struct(_));
        FieldChanges::changed_arguments(call)
            .into_iter()
            .filter(|(_, place)| is_field(place) && place.place_root() == Some(self.root))
            .map(|(position, _)| position)
            .collect()
    }
}
