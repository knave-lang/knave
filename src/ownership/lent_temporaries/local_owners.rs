use super::drop_point::DropPoint;
use super::lenders::Lenders;
use super::reached_value::ReachedValue;
use super::walk_place::WalkPlace;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::ownership::loan_slots::WantedSlots;
use crate::ownership::owned_parameters::OwnedParameters;
use crate::types::{Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

#[derive(Clone, Copy)]
pub(super) struct LocalOwners<'w, 'b, 'p, 'e> {
    pub lenders: &'w Lenders<'p>,
    pub bound: &'w BoundLocals<'b, 'p, 'e>,
    pub parameters: Option<&'w OwnedParameters>,
    pub place: WalkPlace<'w, 'b, 'p, 'e>,
}

impl<'w, 'b, 'p, 'e> LocalOwners<'w, 'b, 'p, 'e> {
    pub(super) fn of_a_call(
        lenders: &'w Lenders<'p>,
        owned_parameters: &'w OwnedParameters,
        (bound, argument_locals): (&'w BoundLocals<'b, 'p, 'e>, &'w BoundLocals<'b, 'p, 'e>),
    ) -> Self {
        Self {
            lenders,
            bound,
            parameters: Some(owned_parameters),
            place: WalkPlace::CallWith(argument_locals),
        }
    }

    pub(super) fn at_a_drop_point(
        point: &'w DropPoint<'b, 'p, 'e>,
        lenders: &'w Lenders<'p>,
    ) -> Self {
        Self {
            lenders,
            bound: point.locals().bound(),
            parameters: None,
            place: WalkPlace::DropPoint(point),
        }
    }

    pub(super) fn followed(&self, value: &TypedExpr) -> Option<BoundLocal<'e>> {
        Some(match self.bound.of(value)? {
            BoundLocal::LoopBinder(looped) if self.owns_its_value(looped.binder) => {
                BoundLocal::Unresolved
            }
            BoundLocal::Untraced(taken) if !self.place.may_leave_a_pattern_on(taken.matched()) => {
                BoundLocal::Unresolved
            }
            bound => bound,
        })
    }

    fn owns_its_value(&self, binder: &TypedBinder) -> bool {
        !self.lenders.program.type_holds_borrow(&binder.ty)
    }

    pub(super) fn parts_passed_on(
        &self,
        holder: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> impl Iterator<Item = (&'e TypedExpr, WantedSlots)> {
        let parts = self.lenders.holders.of(holder, wanted);
        (parts.into_iter().enumerate())
            .filter(move |(position, (part, _))| {
                let local = self.bound.of(part);
                !local.is_some_and(|local| local.is_passed_again((holder, *position)))
            })
            .map(|(_, part)| part)
    }

    pub(super) fn owned_parameter(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        (self.parameters?.hold(value)).then(|| ReachedValue::of(value))
    }

    pub(super) fn field_of_a_parameter(
        &self,
        reference: &'e TypedExpr,
    ) -> Option<ReachedValue<'e>> {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &reference.kind else {
            return None;
        };
        if self.lenders.program.type_holds_borrow(&owner.ty) {
            return None;
        }
        (self.owned_parameter(owner)).map(|_| ReachedValue::of(reference))
    }

    pub(super) fn borrowed_by(&self, argument: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        match &argument.kind {
            TypedExprKind::Borrow(_, local) => self
                .dropped_reference(local, argument)
                .or_else(|| self.owner_of(local)),
            _ => self.owner_of(argument),
        }
    }

    fn dropped_reference(
        &self,
        local: &'e TypedExpr,
        borrow: &TypedExpr,
    ) -> Option<ReachedValue<'e>> {
        let WalkPlace::DropPoint(point) = self.place else {
            return None;
        };
        let initializer = point.locals().reference_let(local)?;
        (local.ty != borrow.ty).then(|| ReachedValue::of(initializer).bound_to(local, initializer))
    }

    fn owner_of(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        self.initializer(value).or_else(|| self.binder(value))
    }

    fn initializer(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let owner = match self.place {
            WalkPlace::CallWith(_) => self.bound.owner(value),
            WalkPlace::DropPoint(point) => point.locals().owner(value),
        };
        owner
            .filter(|initializer| self.holds_own_value(initializer))
            .map(|initializer| ReachedValue::of(initializer).bound_to(value, initializer))
    }

    fn binder(&self, binder: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let owns = self.holds_own_value(self.taken_by(binder)?)
            && !Self::may_be_a_borrow(&binder.ty)
            && !self.lenders.program.type_holds_borrow(&binder.ty);
        owns.then(|| ReachedValue::of(binder))
    }

    fn taken_by(&self, binder: &TypedExpr) -> Option<&'e TypedExpr> {
        match self.place {
            WalkPlace::CallWith(argument_locals) => (self.bound.taken_by_binder(binder))
                .filter(|_| argument_locals.taken_by_binder(binder).is_none()),
            WalkPlace::DropPoint(point) => point.locals().taken_by_binder(binder),
        }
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
}
