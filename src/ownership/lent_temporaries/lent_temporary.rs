use super::argument_scope::ArgumentScope;
use super::drop_scope::DropScope;
use super::emitted_parameters::EmittedParameters;
use super::kept_argument::KeptArgument;
use super::lenders::Lenders;
use super::lent_value::LentValue;
use super::local_owners::LocalOwners;
use super::owned_clones::OwnedClones;
use crate::core::BindingId;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::ownership::call_result_sources::CallResultSources;
use crate::ownership::held_parts::HeldParts;
use crate::ownership::kept_call::KeptCall;
use crate::ownership::kept_temporary_problems::{KeptValue, WrittenParameterUse};
use crate::ownership::owned_parameters::OwnedParameters;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::ownership::result_scope::ResultScope;
use crate::types::owners::BuiltParts;
use crate::types::{
    CopyRules, ParamMode, ParameterModes, SingleInstantiations, Type, TypedBinder, TypedBlock,
    TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct LentTemporary<'p> {
    lenders: Lenders<'p>,
    copy: CopyRules<'p>,
    emitted_parameters: EmittedParameters<'p>,
}

impl<'p> LentTemporary<'p> {
    pub fn new(
        program: &'p TypedProgram,
        sources: CallResultSources<'p>,
        parts: &'p BuiltParts<'p>,
    ) -> Self {
        Self {
            lenders: Lenders {
                program,
                sources,
                holders: HeldParts::new(program),
                parts,
                constants: PromotedConstants::new(program),
                clones: OwnedClones::new(program),
            },
            copy: CopyRules::new(&program.declarations, &program.generics),
            emitted_parameters: EmittedParameters::new(program),
        }
    }

    pub fn argument_scope<'e>(
        &self,
        call: KeptCall<'e>,
        result: ResultScope,
    ) -> ArgumentScope<'_, 'p, 'e> {
        let outliving = result.outliving_value_to_walk(call);
        let argument = &call.argument.value;
        let drops = DropScope::of_an_argument(argument, call.call, self.lenders.program);
        ArgumentScope::new((call.argument, drops), outliving, self.lenders.parts)
    }

    pub fn lent_in<'e>(
        &self,
        parameter: &TypedBinder,
        scope: &ArgumentScope<'_, 'p, 'e>,
        result: ResultScope,
    ) -> Option<LentValue<'e>> {
        let owned_parameters = OwnedParameters::default();
        let locals = (scope.walked_locals(), scope.argument_locals());
        let owners = LocalOwners::of_a_call(&self.lenders, &owned_parameters, locals);
        let reached =
            KeptArgument::new(owners, scope, parameter).temporary(&self.emitted_parameters)?;
        let kind = self.kind_of_kept(scope, result, reached.value());
        Some(LentValue::of(reached, kind))
    }

    fn instantiations(&self) -> &SingleInstantiations {
        &self.lenders.program.ownership.single_instantiations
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
        BoundLocals::in_body(body, self.lenders.parts)
    }

    pub fn lent_from_function(
        &self,
        parameter: &TypedBinder,
        scope: &ArgumentScope<'_, 'p, 'p>,
        result: ResultScope<'_, 'p>,
    ) -> Option<LentValue<'p>> {
        let function_locals = result.function_locals()?;
        let owned_parameters = result.owned_parameters();
        let locals = (function_locals, scope.argument_locals());
        let owners = LocalOwners::of_a_call(&self.lenders, &owned_parameters, locals);
        let reached =
            KeptArgument::new(owners, scope, parameter).temporary(&self.emitted_parameters)?;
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
        outlives.then(|| self.lenders.program.bindings.get(local).name().to_string())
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
            Some(BoundLocal::LoopBinder(binder)) => Some(binder.start),
            Some(BoundLocal::Whole(start, _)) => Some(start),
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
        (self.lent.instantiations())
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
        &self.lent.lenders.program.ownership.parameter_modes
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
        self.lent
            .lenders
            .program
            .bindings
            .get(binding)
            .name()
            .to_string()
    }
}
