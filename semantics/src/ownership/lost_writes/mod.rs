mod parameter_matches;

use parameter_matches::ParameterMatches;

use super::functions::{FunctionInfo, FunctionTable, ParamMode, ParamSlot};
use super::inferred_modes::InferredModes;
use super::modes::ModeInference;
use crate::types::{CopyRules, CopyingUse, InferredCopies, Type, TypedProgram};

pub(super) struct LostWrites<'p> {
    program: &'p TypedProgram,
    functions: &'p FunctionTable,
    copy: CopyRules<'p>,
}

impl<'p> LostWrites<'p> {
    pub(super) fn new(program: &'p TypedProgram, functions: &'p FunctionTable) -> Self {
        Self {
            program,
            functions,
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub(super) fn copies_that_keep_them(
        &self,
        inferred: &InferredModes,
        mut inference: ModeInference,
    ) -> InferredCopies {
        let mut needed = InferredCopies::default();
        let mut found = self.copies_beside_writes(inferred);
        while !found.is_empty() {
            needed.extend(found.clone());
            inference.assume_copies(found);
            found = self.copies_beside_writes(&inference.run());
        }
        needed
    }

    fn copies_beside_writes(&self, inferred: &InferredModes) -> InferredCopies {
        let mut copies = InferredCopies::default();
        for function in self.functions.definitions() {
            for slot in &function.params {
                if let Some(copying) = self.copying_use(slot, inferred)
                    && self.can_reach_the_caller(function, slot)
                {
                    copies.insert(slot.binding, copying);
                }
            }
        }
        copies
    }

    fn copying_use(&self, slot: &ParamSlot, inferred: &InferredModes) -> Option<CopyingUse> {
        let write = inferred.changing_use(slot.binding)?;
        let is_lost = slot.inferable
            && inferred.modes().get(&slot.binding) == Some(&ParamMode::Own)
            && self.is_copy_for_some_callers(slot);
        is_lost.then(|| match inferred.first_owning_use(slot.binding) {
            Some(owning) => CopyingUse::BesideWrite(owning),
            None => CopyingUse::WrittenInLoop(write),
        })
    }

    fn is_copy_for_some_callers(&self, slot: &ParamSlot) -> bool {
        let known = self.known_type(slot);
        if known.is_concrete() {
            self.copy.is_copy(&known)
        } else {
            (self.copy.path_rules()).hold_for_some_instance_when(&known, |_| None)
        }
    }

    fn can_reach_the_caller(&self, function: &FunctionInfo, slot: &ParamSlot) -> bool {
        let matches = ParameterMatches::new(slot.binding, &function.lambda);
        let keeps_its_borrows =
            self.is_used_only_with_borrows(slot) && matches.replace_the_value_beside_its_parts();
        !matches.bind_the_whole_value() && !keeps_its_borrows
    }

    fn is_used_only_with_borrows(&self, slot: &ParamSlot) -> bool {
        let known = self.known_type(slot);
        known.is_concrete() && self.program.type_holds_borrow(&known)
    }

    fn known_type(&self, slot: &ParamSlot) -> Type {
        (self.program.ownership.single_instantiations).instantiated(&slot.ty)
    }
}

#[cfg(test)]
mod tests {
    use super::LostWrites;
    use crate::ownership::copied_parameters::CopiedParameters;
    use crate::ownership::functions::FunctionTable;
    use crate::ownership::modes::ModeInference;
    use crate::typed_fixtures::TypedSource;

    struct CopiedParameterNames;

    impl CopiedParameterNames {
        const KEEP: &str = "(defn keep (kept) kept)";

        fn beside_writes_in(definitions: &str, calls: &str) -> Vec<String> {
            let source = format!("{} {definitions} (defn main () {calls})", Self::KEEP);
            let program = TypedSource::expand(&source).typed();
            let functions = FunctionTable::collect(&program);
            let copied = CopiedParameters::default();
            let inference = ModeInference::new(&program, &functions, &copied);
            let inferred = inference.run();
            let copies =
                LostWrites::new(&program, &functions).copies_that_keep_them(&inferred, inference);
            let mut names: Vec<String> = (functions.definitions())
                .flat_map(|function| &function.params)
                .filter(|slot| copies.include(slot.binding))
                .map(|slot| program.bindings.get(slot.binding).name().to_string())
                .collect();
            names.sort();
            names
        }
    }

    #[test]
    fn a_function_that_passes_its_parameter_on_and_moves_it_is_found_with_the_function_it_calls() {
        let found = CopiedParameterNames::beside_writes_in(
            "(defn replace! (target next) (keep target) (set! target next))
             (defn pass-on! (passed next) (keep passed) (replace! passed next))",
            "(let (size 1 ready true) (pass-on! size 2) (pass-on! ready false))",
        );
        assert_eq!(found, ["passed", "target"]);
    }

    #[test]
    fn a_parameter_with_a_written_type_keeps_its_own_copy() {
        let found = CopiedParameterNames::beside_writes_in(
            "(type replace! (fn (int int) unit))
             (defn replace! (target next) (keep target) (set! target next))",
            "(replace! 1 2)",
        );
        assert!(found.is_empty());
    }

    #[test]
    fn a_parameter_passed_to_a_function_that_turns_out_to_own_it_is_not_changed() {
        let found = CopiedParameterNames::beside_writes_in(
            "(defn first! (target again)
               (match target (whole (keep whole)))
               (set! target target)
               (when again (second! target false)))
             (defn second! (passed again)
               (when again (first! passed false))
               (keep passed)
               (do))",
            "(second! 1 true) (second! true true)",
        );
        assert!(found.is_empty());
    }
}
