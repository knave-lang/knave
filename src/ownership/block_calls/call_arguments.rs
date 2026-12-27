use crate::core::BindingId;
use crate::ownership::ChangedLocals;
use crate::types::{ChangedRoot, PassedCall, Type, TypedArgument, TypedExprKind};

pub(super) struct CallArguments<'a> {
    parameters: &'a [Type],
    arguments: &'a [TypedArgument],
}

impl<'a> CallArguments<'a> {
    pub(super) fn of(PassedCall { callee, arguments }: PassedCall<'a>) -> Self {
        Self {
            parameters: callee.ty.parameters().unwrap_or_default(),
            arguments,
        }
    }

    pub(super) fn lent_roots(&self) -> Vec<(usize, BindingId)> {
        (0..self.arguments.len())
            .filter_map(|position| Some((position, self.lent_root(position)?)))
            .collect()
    }

    pub(super) fn evaluated(&self) -> Vec<usize> {
        (0..self.arguments.len())
            .filter(|position| self.lent_root(*position).is_none())
            .collect()
    }

    pub(super) fn runs_code(&self, position: usize) -> bool {
        let value = &self.arguments[position].value;
        !matches!(value.kind, TypedExprKind::Leaf(_) | TypedExprKind::Fn(_))
            && value.place_root().is_none()
    }

    pub(super) fn acts_by(&self, position: usize, last: usize) -> bool {
        position <= last && (self.runs_code(position) || self.changes_by(position, last))
    }

    pub(super) fn changes(&self, position: usize, root: BindingId) -> bool {
        ChangedLocals::in_value(&self.arguments[position].value).contains(root)
    }

    pub(super) fn mentions(&self, position: usize, root: BindingId) -> bool {
        self.arguments[position].value.mentions_local(root)
    }

    fn lent_root(&self, position: usize) -> Option<BindingId> {
        let parameter = self.parameters.get(position);
        ChangedRoot::place_changed_by(&self.arguments[position], parameter)?.place_root()
    }

    fn changes_by(&self, position: usize, last: usize) -> bool {
        let place = self.arguments[position].value.place_root();
        place.is_some_and(|root| (position + 1..=last).any(|later| self.changes(later, root)))
    }
}
