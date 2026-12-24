use super::argument_walk::ArgumentWalk;
use super::lenders::Lenders;
use super::lent_value::LentValue;
use crate::core::BindingId;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::ownership::call_result_sources::CallResultSources;
use crate::ownership::held_parts::HeldParts;
use crate::ownership::kept_call::KeptCall;
use crate::ownership::kept_temporary_problems::{KeptValue, WrittenParameterUse};
use crate::ownership::owned_parameters::OwnedParameters;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::ownership::result_scope::ResultScope;
use crate::ownership::result_source::ResultSource;
use crate::types::owners::BuiltParts;
use crate::types::{
    CopyRules, ParamMode, ParameterModes, Type, TypedBinder, TypedBlock, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
};

pub struct LentTemporary<'p> {
    lenders: Lenders<'p>,
    copy: CopyRules<'p>,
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
            },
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
            argument_locals: BoundLocals::in_value(call.argument, self.lenders.parts),
            outliving_locals: result
                .outliving_value_to_walk(call)
                .map(|outliving| BoundLocals::in_value(outliving, self.lenders.parts)),
        }
    }

    pub fn lent_in<'e>(
        &self,
        parameter: &TypedBinder,
        scope: &ArgumentScope<'_, 'p, 'e>,
        result: ResultScope,
    ) -> Option<LentValue<'e>> {
        let walk = ArgumentWalk {
            lenders: &self.lenders,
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
        let walk = ArgumentWalk {
            lenders: &self.lenders,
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
        let instantiations = &self.lent.lenders.program.ownership.single_instantiations;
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
