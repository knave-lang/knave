use super::held_loan::HeldLoan;
use super::held_loans::HeldLoans;
use super::receiver_loan::ReceiverLoan;
use super::used_place::UsedPlace;
use crate::core::{BindingId, ReferenceKind};
use crate::ownership::ChangedLocals;
use crate::types::{
    ChangedRoot, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    WrittenBorrows,
};

pub struct ConflictingArguments<'a> {
    parameters: &'a [Type],
    arguments: &'a [TypedArgument],
    receiver: ReceiverLoan,
    lend_mutably: bool,
}

impl<'a> ConflictingArguments<'a> {
    pub fn of(call: PassedCall<'a>) -> Self {
        Self::of_trait_method(call, ReceiverLoan::AsAnyArgument)
    }

    pub fn of_trait_method(
        PassedCall { callee, arguments }: PassedCall<'a>,
        receiver: ReceiverLoan,
    ) -> Self {
        let parameters = callee.ty.parameters().unwrap_or_default();
        let lend_mutably = (arguments.iter().enumerate()).any(|(position, argument)| {
            ChangedRoot::takes_mutably(argument, parameters.get(position))
        });
        Self {
            parameters,
            arguments,
            receiver,
            lend_mutably,
        }
    }

    pub(super) fn last_beside_a_loan(&self) -> Option<usize> {
        if !self.lend_mutably {
            return None;
        }
        self.last_mentioning_a_lent_root()
            .max(self.last_changing_a_passed_on_root())
    }

    pub fn last_behind_a_loan(&self) -> Option<usize> {
        if !self.lend_mutably {
            return None;
        }
        let loans: Vec<_> = (0..self.arguments.len())
            .filter_map(|position| Some((position, self.loan_held_from(position)?)))
            .collect();
        (0..self.arguments.len()).rfind(|position| self.breaks_an_earlier_loan(*position, &loans))
    }

    pub fn movable_beside(&self, already_bound: &[usize]) -> impl Iterator<Item = usize> {
        (0..self.arguments.len()).filter(|position| {
            already_bound.contains(position) || !self.stays_in_the_call(*position)
        })
    }

    pub(super) fn break_a_held_loan(&self, early: &[usize], held: &HeldLoans) -> bool {
        (early.iter().enumerate())
            .filter(|(_, computed)| self.takes_mutably(**computed))
            .any(|(order, computed)| {
                let loans = held.of_mutable_value(&self.arguments[*computed].value);
                early[order + 1..].iter().any(|later| {
                    let later = &self.arguments[*later].value;
                    loans.iter().any(|loan| loan.is_broken_by(later))
                })
            })
    }

    pub fn takes_mutably(&self, position: usize) -> bool {
        ChangedRoot::takes_mutably(&self.arguments[position], self.parameters.get(position))
    }

    fn breaks_an_earlier_loan(&self, position: usize, loans: &[(usize, HeldLoan)]) -> bool {
        let value = &self.arguments[position].value;
        (loans.iter())
            .take_while(|(lent_at, _)| *lent_at < position)
            .any(|(_, loan)| loan.is_broken_by(value))
    }

    fn stays_in_the_call(&self, position: usize) -> bool {
        self.names_or_writes_a_function(position)
            || self.changed_place(position).is_some()
            || self.is_place_lent_after_the_arguments(position)
    }

    fn names_or_writes_a_function(&self, position: usize) -> bool {
        let value = &self.arguments[position].value;
        match &value.kind {
            TypedExprKind::Fn(_) => true,
            TypedExprKind::Leaf(TypedLeaf::Global(..) | TypedLeaf::Rust(_)) => {
                matches!(value.ty, Type::Function(..))
            }
            _ => false,
        }
    }

    fn is_place_lent_after_the_arguments(&self, position: usize) -> bool {
        self.loan_of(position) == ReceiverLoan::AfterTheArguments
            && WrittenBorrows::beneath_every_layer(&self.arguments[position].value)
                .place_root()
                .is_some()
    }

    fn changed_place(&self, position: usize) -> Option<&'a TypedExpr> {
        let parameter = self.parameters.get(position);
        ChangedRoot::place_changed_by(&self.arguments[position], parameter)
            .filter(|place| place.is_place())
    }

    fn loan_held_from(&self, position: usize) -> Option<HeldLoan<'a>> {
        let place = UsedPlace::of(self.changed_place(position)?)?;
        Some(if self.is_started_by_the_call(position) {
            HeldLoan::started_by_the_call(place)
        } else {
            HeldLoan::new(place, ReferenceKind::Mutable)
        })
    }

    fn is_started_by_the_call(&self, position: usize) -> bool {
        match self.loan_of(position) {
            ReceiverLoan::AfterTheArguments => true,
            ReceiverLoan::BeforeTheArguments => false,
            ReceiverLoan::AsAnyArgument => {
                ChangedRoot::of_new_loan(&self.arguments[position]).is_none()
            }
        }
    }

    fn loan_of(&self, position: usize) -> ReceiverLoan {
        if position == 0 {
            self.receiver
        } else {
            ReceiverLoan::AsAnyArgument
        }
    }

    fn last_mentioning_a_lent_root(&self) -> Option<usize> {
        let lent: Vec<BindingId> = self
            .arguments
            .iter()
            .filter_map(ChangedRoot::of_new_loan)
            .collect();
        (0..self.arguments.len()).rposition(|position| {
            !self.takes_mutably(position)
                && lent
                    .iter()
                    .any(|binding| self.arguments[position].value.mentions_local(*binding))
        })
    }

    fn last_changing_a_passed_on_root(&self) -> Option<usize> {
        let passed_on = self.roots_passed_on_mutably();
        let &(first_passed_at, _) = passed_on.first()?;
        let later = first_passed_at + 1;
        let last_after =
            self.arguments[later..]
                .iter()
                .enumerate()
                .rposition(|(offset, argument)| {
                    let changed = ChangedLocals::in_value(&argument.value);
                    passed_on.iter().any(|&(passed_at, binding)| {
                        passed_at < later + offset && changed.contains(binding)
                    })
                })?;
        Some(later + last_after)
    }

    fn roots_passed_on_mutably(&self) -> Vec<(usize, BindingId)> {
        (self.arguments.iter().enumerate())
            .filter_map(|(position, argument)| {
                let parameter = self.parameters.get(position);
                Some((
                    position,
                    ChangedRoot::of_mutable_reborrow(argument, parameter)?,
                ))
            })
            .collect()
    }
}
