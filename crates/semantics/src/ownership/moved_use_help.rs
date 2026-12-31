use rustc_hash::FxHashMap;

use super::captured_use::CapturedUse;
use super::lambda_parameters::LambdaParameters;
use super::moved_use::MovedUse;
use super::moved_value_problems::{CopyBound, MovedValueProblems};
use super::moved_values::MovedValues;
use super::mutation::ChangedValues;
use super::problems::OwnershipProblems;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::Diagnostic;
use crate::types::{CopyRules, GenericId, GenericParam, Pipelines, Type, TypedProgram};

pub(super) struct MovedUseHelp<'h> {
    copy: CopyRules<'h>,
    bindings: &'h BindingArena,
    generics: &'h FxHashMap<GenericId, GenericParam>,
    pipelines: Pipelines<'h>,
    parameters: &'h LambdaParameters,
    changed: &'h ChangedValues,
}

impl<'h> MovedUseHelp<'h> {
    pub(super) fn new(
        program: &'h TypedProgram,
        parameters: &'h LambdaParameters,
        changed: &'h ChangedValues,
    ) -> Self {
        Self {
            copy: CopyRules::new(&program.declarations, &program.generics),
            bindings: &program.bindings,
            generics: &program.generics,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            parameters,
            changed,
        }
    }

    pub(super) fn explained(
        &self,
        moved_use: &MovedUse,
        moved_by_earlier_pass: &MovedValues,
    ) -> Diagnostic {
        let moved = self.moved_value(moved_use, moved_by_earlier_pass);
        if let Some(captured) = CapturedUse::of(moved_use, self.changed) {
            return captured.explained(moved);
        }
        if let Some(diagnostic) = self.bound_help(moved_use, &moved) {
            return diagnostic;
        }
        let place = moved_use.place();
        self.ownership_help(place.root, place.root_type, &moved)
            .unwrap_or_else(|| self.reuse_help(moved, moved_use))
    }

    fn moved_value(&self, moved_use: &MovedUse, moved_by_earlier_pass: &MovedValues) -> Diagnostic {
        let moved_place = moved_use.moved_place(self.bindings);
        if moved_use.moved_by(moved_by_earlier_pass) {
            MovedValueProblems::use_after_earlier_pass_move(moved_place, moved_use.spans())
        } else {
            MovedValueProblems::use_after_move(moved_place, moved_use.spans())
        }
    }

    fn bound_help(&self, moved_use: &MovedUse, moved: &Diagnostic) -> Option<Diagnostic> {
        let place = moved_use.place();
        let moved_closure = matches!(place.root_type, Type::Function(..));
        if moved_closure || moved_use.site().moves_closure_part() {
            return Some(OwnershipProblems::closure_move_help(moved.clone()));
        }
        let Some(Type::Generic(generic)) = place.pair_part_type() else {
            return None;
        };
        if !self.parameters.is_written(place.root) {
            return None;
        }
        let parameter = self.generics.get(generic)?;
        let bound = CopyBound {
            parameter: &parameter.name,
            copy_trait: self.copy.copy_trait_name(self.bindings),
        };
        Some(MovedValueProblems::missing_copy_bound(
            moved_use.moved_place(self.bindings),
            &bound,
            moved_use.spans(),
        ))
    }

    fn ownership_help(
        &self,
        binding: BindingId,
        ty: &Type,
        moved: &Diagnostic,
    ) -> Option<Diagnostic> {
        if matches!(ty, Type::Mut(_, _)) {
            return Some(OwnershipProblems::mut_parameter_move_help(moved.clone()));
        }
        if self.changed.is_changed(binding) {
            return Some(OwnershipProblems::changed_value_help(moved.clone()));
        }
        if self.parameters.contains(binding) && self.changed.is_recursive_argument(binding) {
            return Some(OwnershipProblems::recursive_parameter_help(moved.clone()));
        }
        None
    }

    fn reuse_help(&self, moved: Diagnostic, moved_use: &MovedUse) -> Diagnostic {
        let name = self.bindings.get(moved_use.place().root).name();
        if self.pipelines.is_pipeline(moved_use.place().root_type) {
            return OwnershipProblems::pipeline_help(moved, name);
        }
        MovedValueProblems::reuse_suggestions(moved, moved_use.site(), name)
    }
}
