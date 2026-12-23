use rustc_hash::FxHashMap;

use super::captured_use::CapturedUse;
use super::lambda_parameters::LambdaParameters;
use super::moved_use::MovedUse;
use super::moved_value_problems::{CopyBound, MovedValueProblems};
use super::mutation::ChangedValues;
use super::problems::OwnershipProblems;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::Diagnostic;
use crate::types::{CopyRules, GenericId, GenericParam, Pipelines, Type};

pub(super) struct MovedUseHelp<'h> {
    pub(super) copy: &'h CopyRules<'h>,
    pub(super) bindings: &'h BindingArena,
    pub(super) generics: &'h FxHashMap<GenericId, GenericParam>,
    pub(super) pipelines: Pipelines<'h>,
    pub(super) parameters: &'h LambdaParameters,
    pub(super) changed: &'h ChangedValues,
}

impl MovedUseHelp<'_> {
    pub(super) fn explained(&self, moved_use: &MovedUse, moved: Diagnostic) -> Diagnostic {
        if let Some(captured) = CapturedUse::of(moved_use, self.changed) {
            return captured.explained(moved);
        }
        if let Some(diagnostic) = self.bound_help(moved_use, &moved) {
            return diagnostic;
        }
        let place = moved_use.place;
        self.ownership_help(place.root, place.root_type, &moved)
            .unwrap_or_else(|| self.reuse_help(moved, moved_use))
    }

    fn bound_help(&self, moved_use: &MovedUse, moved: &Diagnostic) -> Option<Diagnostic> {
        let place = moved_use.place;
        if matches!(place.root_type, Type::Function(..)) {
            return Some(OwnershipProblems::closure_move_help(moved.clone()));
        }
        let Some(Type::Generic(generic)) = place.pair_part_type() else {
            return None;
        };
        if !self.parameters.contains(place.root) {
            return None;
        }
        let parameter = self.generics.get(generic)?;
        let bound = CopyBound {
            parameter: &parameter.name,
            copy_trait: self.copy.copy_trait_name(self.bindings),
        };
        let name = self.bindings.get(place.root).name();
        Some(MovedValueProblems::missing_copy_bound(
            moved_use.site.moved_place(name),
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
        let name = self.bindings.get(moved_use.place.root).name();
        if self.pipelines.is_pipeline(moved_use.place.root_type) {
            return OwnershipProblems::pipeline_help(moved, name);
        }
        let site = moved_use.site;
        MovedValueProblems::reuse_suggestions(moved, site, name)
    }
}
