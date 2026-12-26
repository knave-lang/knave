mod argument_scope;
mod lent_value;
mod reached_value;

pub use argument_scope::ArgumentScope;
pub use lent_value::LentValue;
pub use reached_value::ReachedValue;

use super::bound_locals::{BoundLocal, BoundLocals};
use super::call_result_sources::CallResultSources;
use super::kept_call::KeptCall;
use super::kept_temporary_problems::{KeptValue, WrittenParameterUse};
use super::owned_parameters::OwnedParameters;
use super::promoted_constants::PromotedConstants;
use super::result_scope::ResultScope;
use super::result_source::ResultSource;
use crate::core::BindingId;
use crate::types::owners::BuiltParts;
use crate::types::{
    CopyRules, ParamMode, ParameterModes, PositionTie, ReturnedValues, Type, TypedBinder,
    TypedBlock, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct LentTemporary<'p> {
    program: &'p TypedProgram,
    sources: CallResultSources<'p>,
    parts: &'p BuiltParts<'p>,
    constants: PromotedConstants<'p>,
    copy: CopyRules<'p>,
}

impl<'p> LentTemporary<'p> {
    pub fn new(
        program: &'p TypedProgram,
        sources: CallResultSources<'p>,
        parts: &'p BuiltParts<'p>,
    ) -> Self {
        Self {
            program,
            sources,
            parts,
            constants: PromotedConstants::new(program),
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub fn argument_scope<'e>(
        &self,
        call: KeptCall<'e>,
        result: ResultScope,
    ) -> ArgumentScope<'_, 'p, 'e> {
        let outliving = result.outliving_value_to_walk(call);
        ArgumentScope::new(call.argument, outliving, self.parts)
    }

    pub fn lent_in<'e>(
        &self,
        parameter: &TypedBinder,
        scope: &ArgumentScope<'_, 'p, 'e>,
        result: ResultScope,
    ) -> Option<LentValue<'e>> {
        let walk = ArgumentWalk {
            lent: self,
            bound: scope.walked_locals(),
            owned_parameters: &OwnedParameters::default(),
            argument_locals: scope.argument_locals(),
        };
        let reached = walk.first_temporary([scope.kept_by(parameter)])?;
        let kind = self.kind_of_kept(scope, result, reached.value());
        Some(LentValue::of(reached, kind))
    }

    fn kind_of_kept(
        &self,
        scope: &ArgumentScope,
        result: ResultScope,
        value: &TypedExpr,
    ) -> KeptValue {
        let walked = scope.walked_locals();
        if !walked.owns(value) {
            KeptValue::Temporary
        } else if let Some(place) = self.outliving_moved_place_name(walked, result, value) {
            KeptValue::MovedPlace(place)
        } else if scope.argument_locals().owns(value) {
            KeptValue::ArgumentLocal
        } else {
            KeptValue::LeftBlockLocal
        }
    }

    pub fn function_locals<'e>(&self, body: &'e TypedBlock) -> BoundLocals<'_, 'p, 'e> {
        BoundLocals::in_body(body, self.parts)
    }

    pub fn lent_from_function(
        &self,
        parameter: &TypedBinder,
        scope: &ArgumentScope<'_, 'p, 'p>,
        result: ResultScope<'_, 'p>,
    ) -> Option<LentValue<'p>> {
        let function_locals = result.function_locals()?;
        let owned_parameters = result.owned_parameters();
        let walk = ArgumentWalk {
            lent: self,
            bound: function_locals,
            owned_parameters: &owned_parameters,
            argument_locals: scope.argument_locals(),
        };
        let reached = walk.first_temporary([scope.kept_by(parameter)])?;
        let value = reached.value();
        let search = OwnedParameterSearch {
            lent: self,
            bound: function_locals,
            owned_parameters: &owned_parameters,
            result,
        };
        if search.copies(parameter, value) {
            return None;
        }
        if let Some(kind) = search.kept_value(parameter, value) {
            return Some(LentValue::of(reached, kind));
        }
        if let Some(place) = self.outliving_moved_place_name(function_locals, result, value) {
            return Some(LentValue::of(reached, KeptValue::MovedPlace(place)));
        }
        Some(scope.dropped_in_function(reached, function_locals))
    }

    fn copied_into_local(&self, bound: &BoundLocals, value: &TypedExpr) -> bool {
        bound.owns(value) && self.copy.is_copy(&value.ty)
    }

    fn outliving_moved_place_name(
        &self,
        bound: &BoundLocals,
        result: ResultScope,
        place: &TypedExpr,
    ) -> Option<String> {
        let local = Self::first_moved_local(bound, place)?;
        let outlives = result.outlived_by(local, bound);
        outlives.then(|| self.program.bindings.get(local).name().to_string())
    }

    fn first_moved_local(bound: &BoundLocals, place: &TypedExpr) -> Option<BindingId> {
        let moved = Self::moved_local(place)?;
        match Self::moved_from(bound, place) {
            Some(earlier) => Self::first_moved_local(bound, earlier).or(Some(moved)),
            None => Some(moved),
        }
    }

    fn moved_from<'e>(bound: &BoundLocals<'_, '_, 'e>, place: &TypedExpr) -> Option<&'e TypedExpr> {
        match bound.of(place) {
            Some(BoundLocal::LoopBinder(_, start) | BoundLocal::Whole(start)) => Some(start),
            _ => bound.owner(place),
        }
    }

    fn moved_local(place: &TypedExpr) -> Option<BindingId> {
        match place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(binding),
            _ => None,
        }
    }
}

struct OwnedParameterSearch<'w, 'b, 'p, 'e, 'o> {
    lent: &'w LentTemporary<'p>,
    bound: &'w BoundLocals<'b, 'p, 'e>,
    owned_parameters: &'w OwnedParameters,
    result: ResultScope<'o, 'p>,
}

impl OwnedParameterSearch<'_, '_, '_, '_, '_> {
    fn copies(&self, parameter: &TypedBinder, value: &TypedExpr) -> bool {
        self.passes_by_copy(parameter) && self.matched_parameter(value).is_some()
    }

    fn passes_by_copy(&self, parameter: &TypedBinder) -> bool {
        let only_read = self.modes().mode(parameter.binding) == Some(ParamMode::Ref);
        only_read && !parameter.annotated && self.pins_to_copy(&parameter.ty)
    }

    fn pins_to_copy(&self, parameter: &Type) -> bool {
        let Type::Generic(generic) = parameter.referent() else {
            return false;
        };
        let instantiations = &self.lent.program.ownership.single_instantiations;
        instantiations
            .type_of(*generic)
            .is_some_and(|pinned| !pinned.is_reference() && self.lent.copy.is_small_copy(pinned))
    }

    fn kept_value(&self, callee_parameter: &TypedBinder, value: &TypedExpr) -> Option<KeptValue> {
        if self.lent.copied_into_local(self.bound, value) {
            return None;
        }
        if let Some(parameter) = self.matched_parameter(value) {
            let name = self.name_of(parameter);
            return Some(self.kept(self.direct_use(callee_parameter, name)));
        }
        let parameter = LentTemporary::first_moved_local(self.bound, value)
            .filter(|local| self.owned_parameters.binds(*local))?;
        let name = self.name_of(parameter);
        if self.moves_through_loop_binder(value) {
            return Some(self.kept(WrittenParameterUse::MovedIntoLocal(name)));
        }
        Some(self.kept(WrittenParameterUse::Itself(name)))
    }

    fn direct_use(&self, callee_parameter: &TypedBinder, name: String) -> WrittenParameterUse {
        if self.modes().changes(callee_parameter.binding) {
            WrittenParameterUse::Changed(name)
        } else {
            WrittenParameterUse::Itself(name)
        }
    }

    fn modes(&self) -> &ParameterModes {
        &self.lent.program.ownership.parameter_modes
    }

    fn kept(&self, parameter_use: WrittenParameterUse) -> KeptValue {
        self.result.kept_owned_parameter(parameter_use)
    }

    fn matched_parameter(&self, value: &TypedExpr) -> Option<BindingId> {
        let matched = match self.bound.of(value) {
            Some(BoundLocal::Whole(scrutinee) | BoundLocal::PartOf(scrutinee)) => scrutinee,
            _ => value,
        };
        let held = self.owned_parameters.hold(matched);
        held.then(|| matched.place_root()).flatten()
    }

    fn moves_through_loop_binder(&self, place: &TypedExpr) -> bool {
        if let Some(BoundLocal::LoopBinder(..)) = self.bound.of(place) {
            return true;
        }
        LentTemporary::moved_from(self.bound, place)
            .is_some_and(|earlier| self.moves_through_loop_binder(earlier))
    }

    fn name_of(&self, binding: BindingId) -> String {
        self.lent.program.bindings.get(binding).name().to_string()
    }
}

struct ArgumentWalk<'w, 'b, 'p, 'e> {
    lent: &'w LentTemporary<'p>,
    bound: &'w BoundLocals<'b, 'p, 'e>,
    owned_parameters: &'w OwnedParameters,
    argument_locals: &'w BoundLocals<'b, 'p, 'e>,
}

type Follow<'w, 'b, 'p, 'e> =
    fn(&ArgumentWalk<'w, 'b, 'p, 'e>, &'e TypedExpr) -> Option<ReachedValue<'e>>;

impl<'w, 'b, 'p, 'e> ArgumentWalk<'w, 'b, 'p, 'e> {
    fn lent_by(&self, argument: &'e TypedExpr) -> Option<ReachedValue<'e>> {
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
        if let Some(found) = self.through_bound(value, Self::lent_by) {
            return found;
        }
        if value.ty.is_reference() {
            return self.borrowed_through(value);
        }
        let temporary = !value.is_place() && !self.lent.constants.is_promoted(value);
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
            && self.type_owns_its_value(&binder.ty)
            && self.holds_own_value(taken);
        owns.then(|| ReachedValue::of(binder))
    }

    fn type_owns_its_value(&self, ty: &Type) -> bool {
        !Self::may_be_a_borrow(ty) && self.type_holds_no_borrow(ty)
    }

    fn holds_own_value(&self, initializer: &TypedExpr) -> bool {
        if Self::may_be_a_borrow(&initializer.ty) {
            return false;
        }
        match initializer.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => !self.is_borrowed_parameter(binding),
            _ => true,
        }
    }

    fn may_be_a_borrow(ty: &Type) -> bool {
        ty.is_reference() || matches!(ty, Type::Generic(_))
    }

    fn is_borrowed_parameter(&self, binding: BindingId) -> bool {
        self.lent.program.ownership.parameter_modes.borrows(binding)
    }

    fn held_in(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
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
            return self
                .first_temporary(sources)
                .map(|reached| reached.viewed_by(value));
        }
        if let Some(chosen) = self.chosen_values(value) {
            return chosen.into_iter().find_map(|value| self.held_in(value));
        }
        value
            .children()
            .into_iter()
            .find_map(|child| self.held_in(child))
    }

    fn borrowed_through(&self, reference: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        if self.borrows_into_owned_parameter(reference) {
            return Some(ReachedValue::of(reference));
        }
        if let Some(found) = self.through_bound(reference, Self::lent_by) {
            return found;
        }
        if let TypedExprKind::Borrow(..) = reference.kind {
            return self.lent_by(reference);
        }
        if let Some(chosen) = self.chosen_values(reference) {
            return chosen.into_iter().find_map(|value| self.lent_by(value));
        }
        self.first_temporary(self.lent.sources.of(reference)?)
            .map(|reached| reached.viewed_by(reference))
    }

    fn borrows_into_owned_parameter(&self, reference: &TypedExpr) -> bool {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &reference.kind else {
            return false;
        };
        self.owned_parameters.hold(owner) && !self.lent.program.type_holds_borrow(&owner.ty)
    }

    fn through_bound(
        &self,
        value: &'e TypedExpr,
        same_mode: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<Option<ReachedValue<'e>>> {
        match self.bound.of(value)? {
            BoundLocal::Value(bound) => Some(self.through_local(value, bound, same_mode)),
            BoundLocal::LoopBinder(binder, _) if self.type_holds_no_borrow(&binder.ty) => {
                Some(None)
            }
            BoundLocal::LoopBinder(_, start) => Some(self.through_local(value, start, same_mode)),
            BoundLocal::Whole(scrutinee) | BoundLocal::PartOf(scrutinee) => {
                Some(self.through_local(value, scrutinee, Self::held_in))
            }
            BoundLocal::Unresolved => Some(None),
        }
    }

    fn through_local(
        &self,
        local: &'e TypedExpr,
        bound: &'e TypedExpr,
        follow: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<ReachedValue<'e>> {
        follow(self, bound).map(|reached| reached.bound_to(local, bound))
    }

    fn type_holds_no_borrow(&self, ty: &Type) -> bool {
        !self.lent.program.type_holds_borrow(ty)
    }

    fn chosen_values(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        ReturnedValues::new(self.lent.program).chosen_values(value)
    }

    fn first_temporary(
        &self,
        sources: impl IntoIterator<Item = ResultSource<'e>>,
    ) -> Option<ReachedValue<'e>> {
        sources.into_iter().find_map(|source| match source.tie() {
            PositionTie::Lent | PositionTie::LentOutermost => self.lent_by(source.argument()),
            PositionTie::Held | PositionTie::HeldBeneath => self.held_in(source.argument()),
        })
    }
}
