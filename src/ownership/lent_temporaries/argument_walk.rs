use super::lenders::Lenders;
use super::reached_value::ReachedValue;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::ownership::loan_slots::WantedSlots;
use crate::ownership::owned_parameters::OwnedParameters;
use crate::ownership::result_source::ResultSource;
use crate::types::{
    PositionTie, ReturnedValues, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub struct ArgumentWalk<'w, 'b, 'p, 'e> {
    lenders: &'w Lenders<'p>,
    bound: &'w BoundLocals<'b, 'p, 'e>,
    owned_parameters: &'w OwnedParameters,
    argument_locals: &'w BoundLocals<'b, 'p, 'e>,
    template_temporaries: TemplateTemporaries,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TemplateTemporaries {
    DropEarly,
    LiveInTheLet,
}

type Follow<'w, 'b, 'p, 'e> =
    fn(&ArgumentWalk<'w, 'b, 'p, 'e>, &'e TypedExpr, &WantedSlots) -> Option<ReachedValue<'e>>;

impl<'w, 'b, 'p, 'e> ArgumentWalk<'w, 'b, 'p, 'e> {
    pub fn new(
        lenders: &'w Lenders<'p>,
        owned_parameters: &'w OwnedParameters,
        (bound, argument_locals): (&'w BoundLocals<'b, 'p, 'e>, &'w BoundLocals<'b, 'p, 'e>),
    ) -> Self {
        Self {
            lenders,
            bound,
            owned_parameters,
            argument_locals,
            template_temporaries: TemplateTemporaries::DropEarly,
        }
    }

    fn in_a_let(&self) -> Self {
        Self {
            template_temporaries: TemplateTemporaries::LiveInTheLet,
            ..*self
        }
    }

    fn lent_by(&self, argument: &'e TypedExpr, wanted: &WantedSlots) -> Option<ReachedValue<'e>> {
        if wanted.take_the_reference() {
            self.borrowed_whole(argument)
        } else {
            self.held_behind(argument, wanted)
        }
    }

    fn held_behind(
        &self,
        argument: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<ReachedValue<'e>> {
        match &argument.kind {
            TypedExprKind::Borrow(_, value) => self.held_in(value, &wanted.of_the_referent()),
            _ if argument.ty.is_reference() => self.borrowed_through(argument, wanted),
            _ => self.held_in(argument, &wanted.of_the_referent()),
        }
    }

    fn borrowed_whole(&self, argument: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let value = match &argument.kind {
            TypedExprKind::Borrow(_, value) => value,
            _ => argument,
        };
        if let Some(owned) = self
            .owned_by_local(value)
            .or_else(|| self.owning_binder(value))
        {
            return Some(owned);
        }
        let wanted = WantedSlots::all();
        if let Some(found) = self.through_bound(value, &wanted, Self::lent_by) {
            return found;
        }
        if value.ty.is_reference() {
            return self.borrowed_through(value, &wanted);
        }
        let temporary = !value.is_place() && !self.lenders.constants.is_promoted(value);
        (temporary || self.owned_parameters.hold(value)).then(|| ReachedValue::of(value))
    }

    fn owned_by_local(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        self.bound
            .owner(value)
            .filter(|initializer| self.holds_own_value(initializer))
            .map(|initializer| ReachedValue::of(initializer).bound_to(value, initializer))
    }

    fn owning_binder(&self, binder: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let taken = self.bound.taken_by_binder(binder)?;
        let owns = self.argument_locals.taken_by_binder(binder).is_none()
            && !Self::may_be_a_borrow(&binder.ty)
            && self.type_holds_no_borrow(&binder.ty)
            && self.holds_own_value(taken);
        owns.then(|| ReachedValue::of(binder))
    }

    fn holds_own_value(&self, initializer: &TypedExpr) -> bool {
        if Self::may_be_a_borrow(&initializer.ty) {
            return false;
        }
        match initializer.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                !self.lenders.borrow_parameter(binding)
            }
            _ => true,
        }
    }

    fn may_be_a_borrow(ty: &Type) -> bool {
        ty.is_reference() || matches!(ty, Type::Generic(_))
    }

    fn held_in(&self, value: &'e TypedExpr, wanted: &WantedSlots) -> Option<ReachedValue<'e>> {
        if wanted.is_empty() {
            return None;
        }
        if value.ty.is_reference() {
            return self.borrowed_through(value, wanted);
        }
        if !self.lenders.program.type_holds_borrow(&value.ty) {
            return None;
        }
        if let Some(found) = self.through_bound(value, wanted, Self::held_in) {
            return found;
        }
        if let Some(found) = self.kept_by_a_call(value, wanted) {
            return found;
        }
        if let Some(chosen) = self.chosen_values(value) {
            return chosen
                .into_iter()
                .find_map(|value| self.held_in(value, wanted));
        }
        self.first_held(value, wanted)
    }

    fn borrowed_through(
        &self,
        reference: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<ReachedValue<'e>> {
        if self.borrows_into_owned_parameter(reference) {
            return Some(ReachedValue::of(reference));
        }
        if let Some(found) = self.through_bound(reference, wanted, Self::lent_by) {
            return found;
        }
        if let TypedExprKind::Borrow(..) = reference.kind {
            return self.lent_by(reference, wanted);
        }
        if let Some(chosen) = self.chosen_values(reference) {
            return chosen
                .into_iter()
                .find_map(|value| self.lent_by(value, wanted));
        }
        if let Some(found) = self.kept_by_a_call(reference, wanted) {
            return found;
        }
        self.first_held(reference, wanted)
    }

    fn first_held(&self, holder: &'e TypedExpr, wanted: &WantedSlots) -> Option<ReachedValue<'e>> {
        self.lenders
            .holders
            .of(holder, wanted)
            .into_iter()
            .find_map(|(part, wanted)| self.held_in(part, &wanted))
    }

    fn borrows_into_owned_parameter(&self, reference: &TypedExpr) -> bool {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &reference.kind else {
            return false;
        };
        self.owned_parameters.hold(owner) && !self.lenders.program.type_holds_borrow(&owner.ty)
    }

    fn through_bound(
        &self,
        value: &'e TypedExpr,
        wanted: &WantedSlots,
        same_mode: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<Option<ReachedValue<'e>>> {
        match self.bound.of(value)? {
            BoundLocal::Value(bound) => {
                let initializer = self.in_a_let();
                Some(initializer.through_local((value, bound), wanted, same_mode))
            }
            BoundLocal::LoopBinder(binder, _) if self.type_holds_no_borrow(&binder.ty) => {
                Some(None)
            }
            BoundLocal::LoopBinder(_, start) => {
                Some(self.through_local((value, start), wanted, same_mode))
            }
            BoundLocal::Whole(_, taken) | BoundLocal::PartOf(_, taken) => {
                let wanted = self.lenders.holders.of_the_match(taken, value, wanted);
                Some(self.through_local((value, taken.matched), &wanted, Self::held_in))
            }
            BoundLocal::Unresolved => Some(None),
        }
    }

    fn through_local(
        &self,
        (local, bound): (&'e TypedExpr, &'e TypedExpr),
        wanted: &WantedSlots,
        follow: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<ReachedValue<'e>> {
        follow(self, bound, wanted).map(|reached| reached.bound_to(local, bound))
    }

    fn type_holds_no_borrow(&self, ty: &Type) -> bool {
        !self.lenders.program.type_holds_borrow(ty)
    }

    fn chosen_values(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        ReturnedValues::new(self.lenders.program).chosen_values(value)
    }

    fn kept_by_a_call(
        &self,
        call: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<Option<ReachedValue<'e>>> {
        let sources = self.lenders.sources.of(call, wanted)?;
        let kept = self.first_temporary(sources);
        let reached = kept.or_else(|| self.dropped_early_by(call));
        Some(reached.map(|reached| reached.viewed_by(call)))
    }

    fn dropped_early_by(&self, call: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        if self.template_temporaries == TemplateTemporaries::LiveInTheLet {
            return None;
        }
        let in_the_call = BoundLocals::in_value(call, self.lenders.parts);
        let owned_parameters = OwnedParameters::default();
        let locals = (&in_the_call, &in_the_call);
        ArgumentWalk::new(self.lenders, &owned_parameters, locals)
            .first_temporary(self.lenders.sources.dropped_early(call))
    }

    pub fn first_temporary(
        &self,
        sources: impl IntoIterator<Item = ResultSource<'e>>,
    ) -> Option<ReachedValue<'e>> {
        sources.into_iter().find_map(|source| match source.tie() {
            PositionTie::Lent | PositionTie::LentOutermost => {
                self.lent_by(source.argument(), source.wanted())
            }
            PositionTie::Held | PositionTie::HeldBeneath => {
                self.held_in(source.argument(), source.wanted())
            }
        })
    }
}
