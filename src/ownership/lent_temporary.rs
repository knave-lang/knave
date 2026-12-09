use super::bound_locals::{BoundLocal, BoundLocals};
use super::call_result_sources::CallResultSources;
use super::kept_temporary_problems::KeptValue;
use super::place_text::PlaceText;
use super::promoted_constants::PromotedConstants;
use super::result_scope::ResultScope;
use super::result_source::ResultSource;
use crate::core::BindingId;
use crate::types::owners::BuiltParts;
use crate::types::{
    PositionTie, ReturnedValues, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram, TypedStructExpr,
};

pub struct LentTemporary<'p> {
    program: &'p TypedProgram,
    sources: CallResultSources<'p>,
    parts: BuiltParts<'p>,
    constants: PromotedConstants<'p>,
}

impl<'p> LentTemporary<'p> {
    pub fn new(
        program: &'p TypedProgram,
        sources: CallResultSources<'p>,
        parts: BuiltParts<'p>,
    ) -> Self {
        Self {
            program,
            sources,
            parts,
            constants: PromotedConstants::new(program),
        }
    }

    pub fn lent_in<'e>(
        &self,
        parameter: &TypedBinder,
        call: KeptCall<'e>,
    ) -> Option<LentValue<'e>> {
        let walk = ArgumentWalk {
            lent: self,
            bound: BoundLocals::in_value(call.outliving, &self.parts),
        };
        let value =
            walk.first_temporary([ResultSource::kept_by_closure(&parameter.ty, call.argument)])?;
        let kind = self.kept_value(&walk.bound, call, value);
        Some(LentValue { value, kind })
    }

    fn kept_value(&self, bound: &BoundLocals, call: KeptCall, value: &TypedExpr) -> KeptValue {
        if !bound.owns(value) {
            KeptValue::Temporary
        } else if let Some(place) = self.place_outliving_the_result(bound, call.scope, value) {
            KeptValue::MovedPlace(place)
        } else if BoundLocals::in_value(call.argument, &self.parts).owns(value) {
            KeptValue::ArgumentLocal
        } else {
            KeptValue::LeftBlockLocal
        }
    }
    fn place_outliving_the_result(
        &self,
        bound: &BoundLocals,
        scope: ResultScope,
        place: &TypedExpr,
    ) -> Option<String> {
        let root = Self::root_local(place)?;
        if !scope.outlived_by(root, bound) {
            return None;
        }
        PlaceText::new(&self.program.bindings).written(place)
    }

    fn root_local(place: &TypedExpr) -> Option<BindingId> {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(*binding),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => Self::root_local(owner),
            TypedExprKind::Borrow(_, inner) => Self::root_local(inner),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct KeptCall<'e> {
    pub argument: &'e TypedExpr,
    pub outliving: &'e TypedExpr,
    pub scope: ResultScope<'e>,
}

pub struct LentValue<'e> {
    pub value: &'e TypedExpr,
    pub kind: KeptValue,
}

struct ArgumentWalk<'w, 'p, 'e> {
    lent: &'w LentTemporary<'p>,
    bound: BoundLocals<'w, 'p, 'e>,
}

type Follow<'w, 'p, 'e> = fn(&ArgumentWalk<'w, 'p, 'e>, &'e TypedExpr) -> Option<&'e TypedExpr>;

impl<'w, 'p, 'e> ArgumentWalk<'w, 'p, 'e> {
    fn lent_by(&self, argument: &'e TypedExpr) -> Option<&'e TypedExpr> {
        let value = match &argument.kind {
            TypedExprKind::Borrow(_, value) => value,
            _ => argument,
        };
        if let Some(found) = self.through_bound(value, Self::lent_by_local) {
            return found;
        }
        if value.ty.is_reference() {
            return self.borrowed_through(value);
        }
        let owns_its_value = !value.is_place() && !self.lent.constants.is_promoted(value);
        owns_its_value.then_some(value)
    }

    fn lent_by_local(&self, bound: &'e TypedExpr) -> Option<&'e TypedExpr> {
        let moves_into_the_local = bound.is_place() && !bound.ty.is_reference();
        if moves_into_the_local {
            return Some(bound);
        }
        self.lent_by(bound)
    }

    fn held_in(&self, value: &'e TypedExpr) -> Option<&'e TypedExpr> {
        if value.ty.is_reference() {
            return self.borrowed_through(value);
        }
        if !self.lent.program.type_holds_borrow(&value.ty) {
            return None;
        }
        if let Some(found) = self.through_bound(value, Self::held_in) {
            return found;
        }
        if let Some(sources) = self.lent.sources.of(value) {
            return self.first_temporary(sources);
        }
        if let Some(chosen) = self.chosen_values(value) {
            return chosen.into_iter().find_map(|value| self.held_in(value));
        }
        value
            .children()
            .into_iter()
            .find_map(|child| self.held_in(child))
    }

    fn borrowed_through(&self, reference: &'e TypedExpr) -> Option<&'e TypedExpr> {
        if let Some(found) = self.through_bound(reference, Self::lent_by_local) {
            return found;
        }
        if let TypedExprKind::Borrow(..) = reference.kind {
            return self.lent_by(reference);
        }
        if let Some(chosen) = self.chosen_values(reference) {
            return chosen.into_iter().find_map(|value| self.lent_by(value));
        }
        self.first_temporary(self.lent.sources.of(reference)?)
    }

    fn through_bound(
        &self,
        value: &'e TypedExpr,
        same_mode: Follow<'w, 'p, 'e>,
    ) -> Option<Option<&'e TypedExpr>> {
        match self.bound.of(value)? {
            BoundLocal::Value(bound) => Some(same_mode(self, bound)),
            BoundLocal::LoopBinder(binder, _) if self.binder_owns_its_value(&binder.ty) => {
                Some(None)
            }
            BoundLocal::LoopBinder(_, start) => Some(same_mode(self, start)),
            BoundLocal::Within(scrutinee) => Some(self.held_in(scrutinee)),
            BoundLocal::Unresolved => Some(None),
        }
    }

    fn binder_owns_its_value(&self, ty: &Type) -> bool {
        !self.lent.program.type_holds_borrow(ty)
    }

    fn chosen_values(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        ReturnedValues::new(self.lent.program).chosen_values(value)
    }

    fn first_temporary(
        &self,
        sources: impl IntoIterator<Item = ResultSource<'e>>,
    ) -> Option<&'e TypedExpr> {
        sources.into_iter().find_map(|source| match source.tie() {
            PositionTie::Lent => self.lent_by(source.argument()),
            PositionTie::Held | PositionTie::HeldBeneath => self.held_in(source.argument()),
        })
    }
}
