use super::changing_call::ChangingCall;
use super::effects::Effects;
use super::loan_place::LoanPlace;
use crate::types::copy::CopyRules;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(super) struct OwnerReads<'c, 'e> {
    call: &'c ChangingCall<'e>,
    copy: CopyRules<'c>,
}

impl<'c, 'e> OwnerReads<'c, 'e> {
    pub(super) fn new(call: &'c ChangingCall<'e>, copy: CopyRules<'c>) -> Self {
        Self { call, copy }
    }

    pub(super) fn unchanged_by(&self, effects: &[Effects]) -> Option<Vec<(usize, &'e TypedExpr)>> {
        let mut reads = Vec::new();
        for (position, argument) in self.call.read_first() {
            let places = Self::distinct(self.copied_places_of(&argument.value)?);
            reads.extend(places.into_iter().map(|place| (position, place)));
        }
        let is_changed = |(_, read): &(usize, &TypedExpr)| {
            LoanPlace::of(read).is_some_and(|read| effects.iter().any(|other| other.change(&read)))
        };
        (!reads.iter().any(is_changed)).then_some(reads)
    }

    fn copied_places_of(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        if (value.place_root()).is_some_and(|root| self.call.is_owner(root)) {
            return self.is_copied(&value.ty).then(|| vec![value]);
        }
        let places: Option<Vec<_>> = (value.children().into_iter())
            .map(|child| self.copied_places_of(child))
            .collect();
        Some(places?.concat())
    }

    fn is_copied(&self, ty: &Type) -> bool {
        !ty.is_reference() && self.copy.is_copy(ty)
    }

    fn distinct(places: Vec<&TypedExpr>) -> Vec<&TypedExpr> {
        let mut seen: Vec<LoanPlace> = Vec::new();
        let is_new = |place: &&TypedExpr| {
            let place = LoanPlace::of(place).expect("an owner read is a place");
            let is_new = !seen.contains(&place);
            seen.push(place);
            is_new
        };
        places.into_iter().filter(is_new).collect()
    }
}
