use rustc_hash::FxHashSet;

use super::plan::EmitPlan;
use crate::core::ModuleId;
use crate::types::TypedProgram;

pub struct EmittedModules {
    modules: FxHashSet<ModuleId>,
}

impl EmittedModules {
    pub fn of(program: &TypedProgram, plan: &EmitPlan<'_>) -> Self {
        let traits = program.declarations.traits();
        let trait_modules = traits
            .definitions()
            .iter()
            .map(|definition| definition.module);
        let impl_modules = traits
            .impls()
            .iter()
            .map(|implementation| implementation.module);
        let mut modules: FxHashSet<ModuleId> = (plan.item_modules())
            .chain(trait_modules)
            .chain(impl_modules)
            .collect();
        modules.remove(&program.entry);
        Self { modules }
    }

    pub fn walked<'w>(&'w self, program: &'w TypedProgram) -> impl Iterator<Item = ModuleId> + 'w {
        (program.modules.iter())
            .map(|module| module.id)
            .filter(|module| self.modules.contains(module))
    }
}

#[cfg(test)]
mod tests {
    use knave_expand::mangle::NameMangler;

    use super::EmittedModules;
    use crate::core::ModuleId;
    use crate::emit::RustEmitter;
    use crate::emit::plan::EmitPlan;
    use crate::ownership::OwnershipChecker;
    use crate::source::{SourceId, Span};
    use crate::types::{DefinitionTable, TypedProgram, TypedSource};

    struct EmittedModulesFixture {
        program: TypedProgram,
    }

    impl EmittedModulesFixture {
        const USES_NO_PRELUDE_TYPE: &str = "(defn main () (println \"hello\"))";

        const SUMS_THROUGH_A_PRELUDE_FUNCTION: &str =
            "(defn main () (println (sum (map (iter (vec 1 2)) inc))))";

        fn new() -> Self {
            Self::of(Self::USES_NO_PRELUDE_TYPE)
        }

        fn summing() -> Self {
            Self::of(Self::SUMS_THROUGH_A_PRELUDE_FUNCTION)
        }

        fn of(source: &str) -> Self {
            let mut program = TypedSource::expand(source).typed();
            OwnershipChecker::record_regions(&mut program);
            Self { program }
        }

        fn idle_prelude_module(&self) -> (ModuleId, String) {
            let held = (self.program.modules.iter())
                .filter(|module| module.path.as_str().starts_with("prelude"))
                .find(|module| !module.enums.is_empty() || !module.structs.is_empty());
            let module = held.expect("the program holds a prelude module with an unreached type");
            let mut segments = module.path.as_str().rsplit('/');
            let rust_name = NameMangler::value(segments.next().expect("a path has a segment"));
            (module.id, rust_name)
        }

        fn emitted(&self) -> String {
            let entry = Span::new(SourceId::new(0), 0..0);
            let emitted = RustEmitter::emit(&self.program, entry);
            emitted.unwrap_or_else(|_| panic!("the fixture emits")).code
        }

        fn plan(&self) -> EmitPlan<'_> {
            let definitions = DefinitionTable::of(&self.program);
            let reach = &self.program.ownership.reach;
            EmitPlan::build(&self.program, reach, definitions)
                .unwrap_or_else(|_| panic!("the fixture plans"))
        }

        fn walked(&self) -> Vec<ModuleId> {
            let plan = self.plan();
            EmittedModules::of(&self.program, &plan)
                .walked(&self.program)
                .collect()
        }

        fn modules_holding_items(&self) -> Vec<ModuleId> {
            let plan = self.plan();
            (self.program.modules.iter())
                .map(|module| module.id)
                .filter(|module| *module != self.program.entry)
                .filter(|module| !plan.items_of(*module).is_empty())
                .collect()
        }

        fn asked_for_items_while_emitting(&self) -> Vec<ModuleId> {
            let plan = self.plan();
            RustEmitter::emit_planned(&self.program, &plan)
                .unwrap_or_else(|_| panic!("the fixture emits"));
            plan.modules_asked_for_items()
        }
    }

    #[test]
    fn emit_walks_no_prelude_module_without_a_reached_item() {
        let fixture = EmittedModulesFixture::new();
        let (idle, _) = fixture.idle_prelude_module();
        assert!(!fixture.asked_for_items_while_emitting().contains(&idle));
    }

    #[test]
    fn a_prelude_module_without_a_reached_item_emits_no_module() {
        let fixture = EmittedModulesFixture::new();
        let (_, rust_name) = fixture.idle_prelude_module();
        let emitted = fixture.emitted();
        assert!(!emitted.contains(&format!("mod {rust_name} ")), "{emitted}");
    }

    #[test]
    fn emit_walks_each_module_that_holds_a_planned_item() {
        let fixture = EmittedModulesFixture::summing();
        let holding = fixture.modules_holding_items();
        assert!(
            !holding.is_empty(),
            "the fixture plans an item outside the entry"
        );
        let walked = fixture.walked();
        assert!(holding.iter().all(|module| walked.contains(module)));
    }

    #[test]
    fn emit_walks_the_entry_module_apart() {
        let fixture = EmittedModulesFixture::new();
        assert!(!fixture.walked().contains(&fixture.program.entry));
    }
}
