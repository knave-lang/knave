use rustc_hash::FxHashSet;

use self::naming::{EntryNaming, ItemAssignment, ItemDescriptions};
use super::entry_point::EntryPoint;
use super::item_info::ItemInfo;
use super::module_declarations::ModuleDeclarations;
use super::module_index::ModuleIndex;
use super::module_name::ModuleName;
use super::planned_definitions::PlannedDefinitions;
use super::planned_items::PlannedItems;
use super::template::plan_templates::PlanTemplates;
use super::trait_scope::TraitScope;
use super::trait_scopes::TraitScopes;
use crate::core::{BindingId, ModuleId, ModulePath};
use crate::diagnostic::Diagnostics;
use crate::types::{
    DefinitionLookup, DefinitionTable, ProgramReach, TypedDefinition, TypedProgram,
};

mod naming;

pub type EmittedModule = (ModuleId, Vec<String>);

pub struct EmitPlan<'p> {
    program: &'p TypedProgram,
    entry: EntryPoint,
    definitions: PlannedDefinitions<'p>,
    reach: &'p ProgramReach,
    items: PlannedItems,
    module_index: ModuleIndex<'p>,
    emitted_modules: FxHashSet<ModuleId>,
    trait_scopes: TraitScopes<'p>,
    templates: PlanTemplates,
}

impl<'p> EmitPlan<'p> {
    pub fn build(
        program: &'p TypedProgram,
        reach: &'p ProgramReach,
        definitions: DefinitionTable<'p>,
    ) -> Result<Self, Diagnostics> {
        let definitions = PlannedDefinitions::new(program, definitions);
        let descriptions = ItemDescriptions::new(program, reach, &definitions);
        let entry = EntryNaming::new(program, &definitions, &descriptions).entry_point(reach);
        let items = ItemAssignment::new(program, &entry, &descriptions).items(reach)?;
        let declarations = ModuleDeclarations::new(program, items.by_module());
        let emitted_modules = declarations.walked_modules();
        let bodies = declarations.bodies();
        let mut plan = Self {
            program,
            entry,
            definitions,
            reach,
            items,
            module_index: ModuleIndex::new(program),
            emitted_modules,
            trait_scopes: TraitScopes::new(program),
            templates: PlanTemplates::default(),
        };
        plan.record_trait_uses(bodies);
        Ok(plan)
    }

    pub fn reached(&self) -> &[BindingId] {
        &self.reach.reached
    }

    pub fn item(&self, binding: BindingId) -> Option<&ItemInfo> {
        self.items.get(binding)
    }

    pub fn entry(&self) -> &EntryPoint {
        &self.entry
    }

    pub fn templates(&self) -> &PlanTemplates {
        &self.templates
    }

    pub fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.definitions.get(binding)
    }

    pub fn items_of(&self, module: ModuleId) -> &[BindingId] {
        self.items.in_module(module)
    }

    pub fn emitted_modules(&self) -> impl Iterator<Item = EmittedModule> + '_ {
        (self.program.modules.iter())
            .filter(|module| self.emitted_modules.contains(&module.id))
            .map(|module| (module.id, Self::segments_of(&module.path)))
    }

    pub fn path_to(&self, binding: BindingId, from: ModuleId) -> String {
        let info = self
            .items
            .get(binding)
            .expect("a path names a planned item");
        if info.module == from {
            return info.name.clone();
        }
        let mut segments = vec!["crate".to_string()];
        segments.extend(self.module_segments(info.module));
        segments.push(info.name.clone());
        segments.join("::")
    }

    pub fn trait_path(&self, binding: BindingId, from: ModuleId) -> String {
        let traits = &self.program.declarations.traits();
        if let Some(path) = traits.rust_paths().written(binding) {
            return path.to_string();
        }
        let definition = traits
            .definitions()
            .iter()
            .find(|trait_definition| trait_definition.binding == binding)
            .expect("a trait method names a trait definition");
        if definition.module == from {
            return definition.rust_name.to_string();
        }
        let mut segments = vec!["crate".to_string()];
        segments.extend(self.module_segments(definition.module));
        segments.push(definition.rust_name.to_string());
        segments.join("::")
    }

    pub(super) fn trait_scope(&self, module: ModuleId) -> TraitScope<'_> {
        self.trait_scopes.of_module(module)
    }

    fn record_trait_uses(&mut self, bodies: Vec<(ModuleId, BindingId)>) {
        for (module, body) in bodies {
            if let Some(definition) = self.definition(body) {
                self.trait_scopes.record_uses(module, &definition.value);
            }
        }
    }

    fn module_segments(&self, module: ModuleId) -> Vec<String> {
        if module == self.program.entry {
            return Vec::new();
        }
        Self::segments_of(&self.module_index.module(module).path)
    }

    fn segments_of(path: &ModulePath) -> Vec<String> {
        path.as_str()
            .split(ModulePath::SEPARATOR)
            .map(ModuleName::of)
            .collect()
    }

    pub fn rust_names(&self) -> impl Iterator<Item = (&str, &str)> {
        self.items.iter().map(|(binding, info)| {
            (
                info.name.as_str(),
                self.program.bindings.get(*binding).name(),
            )
        })
    }
}

impl<'p> DefinitionLookup<'p> for EmitPlan<'p> {
    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        EmitPlan::definition(self, binding)
    }
}

#[cfg(test)]
mod tests {
    use knave_expand::mangle::NameMangler;

    use super::EmitPlan;
    use crate::core::{ModuleId, ModulePath};
    use crate::emit::RustEmitter;
    use crate::ownership::OwnershipChecker;
    use crate::source::{SourceId, Span};
    use crate::types::{DefinitionTable, TypedProgram, TypedSource};

    struct ModuleWalkFixture {
        program: TypedProgram,
    }

    impl ModuleWalkFixture {
        const USES_NO_PRELUDE_TYPE: &str = "(defn main () (println \"hello\"))";
        const SUMS_THROUGH_A_PRELUDE_FUNCTION: &str =
            "(defn main () (println (sum (map (iter (vec 1 2)) inc))))";

        fn printing() -> Self {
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
            let mut segments = module.path.as_str().rsplit(ModulePath::SEPARATOR);
            let rust_name = NameMangler::value(segments.next().expect("a path has a segment"));
            (module.id, rust_name)
        }

        fn plan(&self) -> EmitPlan<'_> {
            let definitions = DefinitionTable::of(&self.program);
            let reach = &self.program.ownership.reach;
            EmitPlan::build(&self.program, reach, definitions)
                .unwrap_or_else(|_| panic!("the fixture plans"))
        }

        fn walked(&self) -> Vec<ModuleId> {
            let plan = self.plan();
            plan.emitted_modules().map(|(module, _)| module).collect()
        }

        fn modules_holding_items(&self) -> Vec<ModuleId> {
            let plan = self.plan();
            (self.program.modules.iter())
                .map(|module| module.id)
                .filter(|module| *module != self.program.entry)
                .filter(|module| !plan.items_of(*module).is_empty())
                .collect()
        }

        fn emitted(&self) -> String {
            let entry = Span::new(SourceId::new(0), 0..0);
            let emitted = RustEmitter::emit(&self.program, entry);
            emitted.unwrap_or_else(|_| panic!("the fixture emits")).code
        }
    }

    #[test]
    fn the_plan_walks_no_prelude_module_without_a_reached_item() {
        let fixture = ModuleWalkFixture::printing();
        let (idle, _) = fixture.idle_prelude_module();
        assert!(!fixture.walked().contains(&idle));
    }

    #[test]
    fn a_prelude_module_without_a_reached_item_emits_no_module() {
        let fixture = ModuleWalkFixture::printing();
        let (_, rust_name) = fixture.idle_prelude_module();
        let emitted = fixture.emitted();
        assert!(!emitted.contains(&format!("mod {rust_name} ")), "{emitted}");
    }

    #[test]
    fn the_plan_walks_each_module_that_holds_a_planned_item() {
        let fixture = ModuleWalkFixture::summing();
        let holding = fixture.modules_holding_items();
        assert!(
            !holding.is_empty(),
            "the fixture plans an item outside the entry"
        );
        let walked = fixture.walked();
        assert!(holding.iter().all(|module| walked.contains(module)));
    }

    #[test]
    fn the_plan_walks_the_entry_module_apart() {
        let fixture = ModuleWalkFixture::printing();
        assert!(!fixture.walked().contains(&fixture.program.entry));
    }

    struct EntryFixture {
        source: TypedSource,
    }

    impl EntryFixture {
        const ENTRY_BESIDE_A_WRITTEN_MAIN: &str = "
            (defn main () (println \"written\"))
            (defn start () (main))";

        fn entering_at(name: &str) -> Self {
            let mut source = TypedSource::expand(Self::ENTRY_BESIDE_A_WRITTEN_MAIN);
            source.enter_at(name);
            Self { source }
        }

        fn emitted(&self) -> String {
            let mut program = self.source.typed();
            OwnershipChecker::record_regions(&mut program);
            RustEmitter::emit(&program, Span::new(SourceId::new(0), 0..0))
                .unwrap_or_else(|_| panic!("the fixture emits"))
                .code
        }
    }

    #[test]
    fn the_entry_takes_the_rust_name_main_from_a_written_main() {
        let emitted = EntryFixture::entering_at("start").emitted();
        assert!(emitted.contains("fn main() {"), "{emitted}");
        assert!(emitted.contains("fn main_2() {"), "{emitted}");
        assert!(!emitted.contains("fn start"), "{emitted}");
    }

    #[test]
    fn a_written_main_that_is_the_entry_keeps_its_name() {
        let emitted = EntryFixture::entering_at("main").emitted();
        assert!(emitted.contains("fn main() {"), "{emitted}");
        assert!(!emitted.contains("main_2"), "{emitted}");
    }
}
