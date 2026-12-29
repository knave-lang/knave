use super::used_places::UsedPlaces;
use crate::ownership::changed_places::ChangedPlaces;
use crate::ownership::loans::LoanPlace;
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

    pub(super) fn lent_places(&self) -> Vec<(usize, LoanPlace)> {
        (0..self.arguments.len())
            .filter_map(|position| Some((position, self.lent_place(position)?)))
            .collect()
    }

    pub(super) fn evaluated(&self) -> impl Iterator<Item = usize> {
        (0..self.arguments.len()).filter(|position| self.is_evaluated(*position))
    }

    pub(super) fn is_evaluated(&self, position: usize) -> bool {
        self.lent_place(position).is_none()
    }

    pub(super) fn runs_code(&self, position: usize) -> bool {
        let value = &self.arguments[position].value;
        !matches!(value.kind, TypedExprKind::Leaf(_) | TypedExprKind::Fn(_))
            && value.place_root().is_none()
    }

    pub(super) fn changes(&self, position: usize, lent: &LoanPlace) -> bool {
        ChangedPlaces::in_value(&self.arguments[position].value)
            .filter_map(LoanPlace::of)
            .any(|changed| changed.overlaps(lent))
    }

    pub(super) fn uses(&self, position: usize, lent: &LoanPlace) -> bool {
        UsedPlaces::of(&self.arguments[position].value).overlap(lent)
    }

    fn lent_place(&self, position: usize) -> Option<LoanPlace> {
        let parameter = self.parameters.get(position);
        LoanPlace::of(ChangedRoot::place_changed_by(
            &self.arguments[position],
            parameter,
        )?)
    }
}
