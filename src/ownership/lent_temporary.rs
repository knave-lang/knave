use super::bound_locals::{BoundLocal, BoundLocals};
use super::call_result_sources::CallResultSources;
use super::held_parts::HeldParts;
use super::kept_call::KeptCall;
use super::kept_temporary_problems::{KeptValue, WrittenParameterUse};
use super::lent_value::LentValue;
use super::loan_slots::WantedSlots;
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
    holders: HeldParts<'p>,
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
            holders: HeldParts::new(program),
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
        ArgumentScope {
            argument: call.argument,
            argument_locals: BoundLocals::in_value(call.argument, self.parts),
            outliving_locals: result
                .outliving_value_to_walk(call)
                .map(|outliving| BoundLocals::in_value(outliving, self.parts)),
        }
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
            argument_locals: &scope.argument_locals,
        };
        let value = walk.first_temporary([scope.kept_by(parameter)])?;
        let kind = self.kind_of_kept(scope, result, value);
        Some(LentValue::of(value, kind))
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
        } else if scope.argument_locals.owns(value) {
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
            argument_locals: &scope.argument_locals,
        };
        let value = walk.first_temporary([scope.kept_by(parameter)])?;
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
            return Some(LentValue::of(value, kind));
        }
        if let Some(place) = self.outliving_moved_place_name(function_locals, result, value) {
            return Some(LentValue::of(value, KeptValue::MovedPlace(place)));
        }
        Some(scope.dropped_in_function(value, function_locals))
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
            Some(BoundLocal::LoopBinder(_, start) | BoundLocal::Whole(start, _)) => Some(start),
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
            Some(BoundLocal::Whole(scrutinee, _) | BoundLocal::PartOf(scrutinee, _)) => scrutinee,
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

pub struct ArgumentScope<'b, 'p, 'e> {
    argument: &'e TypedExpr,
    argument_locals: BoundLocals<'b, 'p, 'e>,
    outliving_locals: Option<BoundLocals<'b, 'p, 'e>>,
}

impl<'b, 'p, 'e> ArgumentScope<'b, 'p, 'e> {
    fn walked_locals(&self) -> &BoundLocals<'b, 'p, 'e> {
        self.outliving_locals
            .as_ref()
            .unwrap_or(&self.argument_locals)
    }

    fn kept_by(&self, parameter: &TypedBinder) -> ResultSource<'e> {
        ResultSource::kept_by_closure(&parameter.ty, self.argument)
    }

    fn dropped_in_function(
        &self,
        value: &'e TypedExpr,
        function_locals: &BoundLocals<'_, 'p, 'e>,
    ) -> LentValue<'e> {
        if self.argument_locals.owns(value) {
            LentValue::of(value, KeptValue::ArgumentLocal)
        } else if function_locals.owns(value) {
            LentValue {
                labeled: self.argument,
                kept: value,
                kind: KeptValue::FunctionLocal,
            }
        } else {
            LentValue::of(value, KeptValue::Temporary)
        }
    }
}

struct ArgumentWalk<'w, 'b, 'p, 'e> {
    lent: &'w LentTemporary<'p>,
    bound: &'w BoundLocals<'b, 'p, 'e>,
    owned_parameters: &'w OwnedParameters,
    argument_locals: &'w BoundLocals<'b, 'p, 'e>,
}

type Follow<'w, 'b, 'p, 'e> =
    fn(&ArgumentWalk<'w, 'b, 'p, 'e>, &'e TypedExpr, &WantedSlots) -> Option<&'e TypedExpr>;

impl<'w, 'b, 'p, 'e> ArgumentWalk<'w, 'b, 'p, 'e> {
    fn lent_by(&self, argument: &'e TypedExpr, wanted: &WantedSlots) -> Option<&'e TypedExpr> {
        if wanted.take_the_reference() {
            self.borrowed_whole(argument)
        } else {
            self.held_behind(argument, wanted)
        }
    }

    fn held_behind(&self, argument: &'e TypedExpr, wanted: &WantedSlots) -> Option<&'e TypedExpr> {
        match &argument.kind {
            TypedExprKind::Borrow(_, value) => self.held_in(value, &wanted.of_the_referent()),
            _ if argument.ty.is_reference() => self.borrowed_through(argument, wanted),
            _ => self.held_in(argument, &wanted.of_the_referent()),
        }
    }

    fn borrowed_whole(&self, argument: &'e TypedExpr) -> Option<&'e TypedExpr> {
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
        let temporary = !value.is_place() && !self.lent.constants.is_promoted(value);
        (temporary || self.owned_parameters.hold(value)).then_some(value)
    }

    fn owned_by_local(&self, value: &'e TypedExpr) -> Option<&'e TypedExpr> {
        self.bound
            .owner(value)
            .filter(|initializer| self.holds_own_value(initializer))
    }

    fn owning_binder(&self, binder: &'e TypedExpr) -> Option<&'e TypedExpr> {
        let taken = self.bound.taken_by_binder(binder)?;
        let owns = self.argument_locals.taken_by_binder(binder).is_none()
            && self.type_owns_its_value(&binder.ty)
            && self.holds_own_value(taken);
        owns.then_some(binder)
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

    fn held_in(&self, value: &'e TypedExpr, wanted: &WantedSlots) -> Option<&'e TypedExpr> {
        if wanted.is_empty() {
            return None;
        }
        if value.ty.is_reference() {
            return self.borrowed_through(value, wanted);
        }
        if !self.lent.program.type_holds_borrow(&value.ty) {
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
    ) -> Option<&'e TypedExpr> {
        if self.borrows_into_owned_parameter(reference) {
            return Some(reference);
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

    fn first_held(&self, holder: &'e TypedExpr, wanted: &WantedSlots) -> Option<&'e TypedExpr> {
        self.lent
            .holders
            .of(holder, wanted)
            .into_iter()
            .find_map(|(part, wanted)| self.held_in(part, &wanted))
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
        wanted: &WantedSlots,
        same_mode: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<Option<&'e TypedExpr>> {
        match self.bound.of(value)? {
            BoundLocal::Value(bound) => Some(same_mode(self, bound, wanted)),
            BoundLocal::LoopBinder(binder, _) if self.type_holds_no_borrow(&binder.ty) => {
                Some(None)
            }
            BoundLocal::LoopBinder(_, start) => Some(same_mode(self, start, wanted)),
            BoundLocal::Whole(_, taken) | BoundLocal::PartOf(_, taken) => {
                let wanted = self.lent.holders.of_the_match(taken, value, wanted);
                Some(self.held_in(taken.matched, &wanted))
            }
            BoundLocal::Unresolved => Some(None),
        }
    }

    fn type_holds_no_borrow(&self, ty: &Type) -> bool {
        !self.lent.program.type_holds_borrow(ty)
    }

    fn chosen_values(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        ReturnedValues::new(self.lent.program).chosen_values(value)
    }

    fn kept_by_a_call(
        &self,
        call: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<Option<&'e TypedExpr>> {
        let sources = self.lent.sources.of(call, wanted)?;
        let kept = self.first_temporary(sources);
        Some(kept.or_else(|| self.dropped_early_by(call)))
    }

    fn dropped_early_by(&self, call: &'e TypedExpr) -> Option<&'e TypedExpr> {
        let in_the_call = BoundLocals::in_value(call, self.lent.parts);
        let walk = ArgumentWalk {
            lent: self.lent,
            bound: &in_the_call,
            owned_parameters: &OwnedParameters::default(),
            argument_locals: &in_the_call,
        };
        walk.first_temporary(self.lent.sources.dropped_early(call))
    }

    fn first_temporary(
        &self,
        sources: impl IntoIterator<Item = ResultSource<'e>>,
    ) -> Option<&'e TypedExpr> {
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
