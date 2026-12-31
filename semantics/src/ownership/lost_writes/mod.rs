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
        let is_lost = inferred.modes().get(&slot.binding) == Some(&ParamMode::Own)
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
    use rustc_hash::FxHashSet;

    use super::LostWrites;
    use crate::ownership::copied_parameters::CopiedParameters;
    use crate::ownership::functions::FunctionTable;
    use crate::ownership::modes::ModeInference;
    use crate::typed_fixtures::TypedSource;
    use crate::types::{SingleInstantiations, Type, TypedProgram};

    struct LostWritesFixture {
        program: TypedProgram,
    }

    impl LostWritesFixture {
        const KEEP: &str = "(defn keep (kept) kept)";

        fn new(definitions: &str, calls: &str) -> Self {
            let source = format!("{} {definitions} (defn main () {calls})", Self::KEEP);
            Self {
                program: TypedSource::expand(&source).typed(),
            }
        }

        fn used_only_at(mut self, instance: &Type) -> Self {
            let generics = self.program.generics.keys();
            let types = generics.map(|generic| (*generic, instance.clone()));
            self.program.ownership.single_instantiations =
                SingleInstantiations::new(types.collect(), FxHashSet::default());
            self
        }

        fn copied_parameters(&self) -> Vec<String> {
            let functions = FunctionTable::collect(&self.program);
            let copied = CopiedParameters::default();
            let inference = ModeInference::new(&self.program, &functions, &copied);
            let inferred = inference.run();
            let copies = LostWrites::new(&self.program, &functions)
                .copies_that_keep_them(&inferred, inference);
            let mut names: Vec<String> = (functions.definitions())
                .flat_map(|function| &function.params)
                .filter(|slot| copies.include(slot.binding))
                .map(|slot| self.program.bindings.get(slot.binding).name().to_string())
                .collect();
            names.sort();
            names
        }
    }

    #[test]
    fn a_function_that_passes_its_parameter_on_and_moves_it_is_found_with_the_function_it_calls() {
        let found = LostWritesFixture::new(
            "(defn replace! (target next) (keep target) (set! target next))
             (defn pass-on! (passed next) (keep passed) (replace! passed next))",
            "(let (size 1 ready true) (pass-on! size 2) (pass-on! ready false))",
        )
        .copied_parameters();
        assert_eq!(found, ["passed", "target"]);
    }

    #[test]
    fn a_parameter_with_a_written_type_keeps_its_own_copy() {
        let found = LostWritesFixture::new(
            "(type replace! (fn (int int) unit))
             (defn replace! (target next) (keep target) (set! target next))",
            "(replace! 1 2)",
        )
        .copied_parameters();
        assert!(found.is_empty());
    }

    #[test]
    fn a_parameter_passed_to_a_function_that_turns_out_to_own_it_is_not_changed() {
        let found = LostWritesFixture::new(
            "(defn first! (target again)
               (match target (none (do)) ((some _part) (set! target none)))
               (when again (second! target false)))
             (defn second! (passed again)
               (when again (first! passed false))
               (keep passed)
               (do))",
            "(second! (some \"a\") true)",
        )
        .used_only_at(&Type::str_ref())
        .copied_parameters();
        assert!(found.is_empty());
    }

    #[test]
    fn a_parameter_that_a_match_binds_whole_is_not_copied() {
        let found = LostWritesFixture::new(
            "(defn replace! (target next)
               (match target (whole (println whole)))
               (set! target next)
               (keep target))",
            "(let (size 1 ready true) (replace! size 2) (replace! ready false))",
        )
        .copied_parameters();
        assert!(found.is_empty());
    }

    #[test]
    fn a_value_without_borrows_replaced_beside_its_parts_is_copied() {
        let found = LostWritesFixture::new(
            "(defn exchange! (both)
               (match both ((pair left right) (keep both) (set! both (pair right left)))))",
            "(exchange! (pair true false))",
        )
        .used_only_at(&Type::bool())
        .copied_parameters();
        assert_eq!(found, ["both"]);
    }

    #[test]
    fn a_value_with_borrows_replaced_beside_its_parts_is_not_copied() {
        let found = LostWritesFixture::new(
            "(defn exchange! (both)
               (match both ((pair left right) (keep both) (set! both (pair right left)))))",
            "(exchange! (pair \"a\" \"b\"))",
        )
        .used_only_at(&Type::str_ref())
        .copied_parameters();
        assert!(found.is_empty());
    }

    #[test]
    fn a_borrow_replaced_beside_a_pattern_without_parts_is_copied() {
        let found = LostWritesFixture::new(
            "(defn replace! (held next)
               (match held (none (keep held) (set! held next)) ((some _) (do))))",
            "(replace! (some \"a\") none)",
        )
        .used_only_at(&Type::str_ref())
        .copied_parameters();
        assert_eq!(found, ["held"]);
    }

    #[test]
    fn a_borrow_replaced_after_its_parts_are_read_is_copied() {
        let found = LostWritesFixture::new(
            "(defn replace! (held next)
               (match held (none (do)) ((some part) (keep part) (do)))
               (keep held)
               (set! held next))",
            "(replace! (some \"a\") none)",
        )
        .used_only_at(&Type::str_ref())
        .copied_parameters();
        assert_eq!(found, ["held"]);
    }

    #[test]
    fn a_value_of_an_open_type_with_a_borrow_replaced_beside_its_parts_is_copied() {
        let found = LostWritesFixture::new(
            "(defn rename! (both)
               (match both ((pair left right) (keep both) (set! both (pair \"b\" right)))))",
            "(rename! (pair \"a\" 1)) (rename! (pair \"a\" true))",
        )
        .copied_parameters();
        assert_eq!(found, ["both"]);
    }
}
