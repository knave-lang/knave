use super::changes::InPlaceChanges;
use super::functions::{FunctionInfo, FunctionTable, ParamMode, ParamSlot};
use super::inferred_modes::InferredModes;
use super::modes::ModeInference;
use crate::core::BindingId;
use crate::types::{CopyRules, InferredCopies, Type, TypedProgram};

pub(super) struct ChangedCopies<'p> {
    program: &'p TypedProgram,
    functions: &'p FunctionTable,
    copy: CopyRules<'p>,
}

impl<'p> ChangedCopies<'p> {
    pub(super) fn new(program: &'p TypedProgram, functions: &'p FunctionTable) -> Self {
        Self {
            program,
            functions,
            copy: Self::copy_rules(program),
        }
    }

    pub(super) fn needed_under(&self, inferred: &InferredModes) -> InferredCopies {
        let mut inference = self.inference();
        let mut needed = InferredCopies::default();
        let mut lost = self.lost_changes(&inference, inferred);
        while !lost.is_empty() {
            inference.copy_parameters(lost.parameters());
            needed.extend(lost);
            lost = self.lost_changes(&inference, &inference.run());
        }
        needed
    }

    fn inference(&self) -> ModeInference<'p> {
        ModeInference::new(self.functions, Self::copy_rules(self.program))
    }

    fn copy_rules(program: &'p TypedProgram) -> CopyRules<'p> {
        CopyRules::new(&program.declarations, &program.generics)
    }

    fn lost_changes(&self, inference: &ModeInference, inferred: &InferredModes) -> InferredCopies {
        let mut lost = InferredCopies::default();
        for binding in self.functions.definition_bindings() {
            let function = (self.functions.definition(binding)).expect("the binding is defined");
            if self.may_lose_a_change(function, inferred) {
                lost.extend(self.lost_in(binding, inference, inferred));
            }
        }
        lost
    }

    fn may_lose_a_change(&self, function: &FunctionInfo, inferred: &InferredModes) -> bool {
        (function.params.iter())
            .any(|slot| inferred.may_change(slot.binding) && self.is_owned_copy(slot, inferred))
    }

    fn lost_in(
        &self,
        function: BindingId,
        inference: &ModeInference,
        inferred: &InferredModes,
    ) -> InferredCopies {
        let usage = inference.usage(function, inferred.modes());
        let info = self.functions.definition(function);
        let owned = (info.into_iter())
            .flat_map(|info| &info.params)
            .filter(|slot| self.is_owned_copy(slot, inferred));
        let mut lost = InferredCopies::default();
        for slot in owned {
            if let Some(change) = usage.changing_uses.get(&slot.binding) {
                match usage.owning_uses.get(&slot.binding) {
                    Some(copied) => lost.copy_beside_change(slot.binding, *copied),
                    None => lost.change_in_loop(slot.binding, *change),
                }
            }
        }
        lost
    }

    fn is_owned_copy(&self, slot: &ParamSlot, inferred: &InferredModes) -> bool {
        let bounded = &self.program.ownership.changed_copies;
        slot.inferable
            && bounded.copying_use(slot.binding).is_none()
            && inferred.modes().get(&slot.binding) == Some(&ParamMode::Own)
            && self.is_copy_for_some_callers(slot)
    }

    fn is_copy_for_some_callers(&self, slot: &ParamSlot) -> bool {
        let instantiations = &self.program.ownership.single_instantiations;
        let known = instantiations.known_type(&slot.ty);
        if known.is_concrete() {
            self.is_copy_through_its_parts(slot) && !self.stops_copying_once_changed(&known)
        } else {
            (self.copy.path_rules()).hold_for_some_instance_when(&known, |_| None)
        }
    }

    fn is_copy_through_its_parts(&self, slot: &ParamSlot) -> bool {
        let instantiations = &self.program.ownership.single_instantiations;
        let parts = |part: &Type| match part {
            Type::Generic(_) => Some(self.copy.is_copy(&instantiations.known_type(part))),
            _ => None,
        };
        self.copy.path_rules().hold_when(&slot.ty, parts)
    }

    fn stops_copying_once_changed(&self, known: &Type) -> bool {
        matches!(known, Type::Named(named, _) if InPlaceChanges::infers_copy(self.program, *named))
    }
}
