use std::collections::BTreeSet;

use knave_expand::mangle::NameMangler;
use rustc_hash::{FxHashMap, FxHashSet};

use super::entry_point::EntryPoint;
use super::item_info::ItemInfo;
use super::item_kind::ItemKind;
use super::item_visibilities::ItemVisibilities;
use super::module_declarations::ModuleDeclarations;
use super::module_index::ModuleIndex;
use super::module_name::ModuleName;
use super::planned_definitions::PlannedDefinitions;
use super::planned_items::PlannedItems;
use super::problems::EmitProblems;
use super::template::plan_templates::PlanTemplates;
use super::trait_use_search::TraitUseSearch;
use crate::core::{BindingId, ModuleId, ModulePath};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{
    DefinitionLookup, DefinitionTable, ProgramReach, TypedDefinition, TypedExprKind, TypedProgram,
};

pub type EmittedModule = (ModuleId, Vec<String>);

pub struct EmitPlan<'p> {
    program: &'p TypedProgram,
    entry: EntryPoint,
    definitions: PlannedDefinitions<'p>,
    reach: &'p ProgramReach,
    visibilities: ItemVisibilities,
    items: PlannedItems,
    module_index: ModuleIndex<'p>,
    emitted_modules: FxHashSet<ModuleId>,
    trait_uses: FxHashMap<ModuleId, BTreeSet<BindingId>>,
    templates: PlanTemplates,
}

impl<'p> DefinitionLookup<'p> for EmitPlan<'p> {
    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        EmitPlan::definition(self, binding)
    }
}

impl<'p> EmitPlan<'p> {
    const ENTRY_RUST_NAME: &'static str = "main";
    const FIRST_RENAME_SUFFIX: usize = 2;

    pub fn build(
        program: &'p TypedProgram,
        reach: &'p ProgramReach,
        definitions: DefinitionTable<'p>,
    ) -> Result<Self, Diagnostics> {
        let mut plan = Self {
            program,
            entry: EntryPoint::new(reach.main),
            definitions: PlannedDefinitions::new(program, definitions),
            reach,
            visibilities: ItemVisibilities::new(
                program
                    .modules
                    .iter()
                    .flat_map(|module| module.exports.iter().copied())
                    .collect(),
                reach.used_from_other_modules.clone(),
            ),
            items: PlannedItems::default(),
            module_index: ModuleIndex::new(program),
            emitted_modules: FxHashSet::default(),
            trait_uses: FxHashMap::default(),
            templates: PlanTemplates::default(),
        };
        plan.entry.name_body(plan.choose_main_body_name());
        plan.assign_items()?;
        plan.items
            .group_by_module(&program.ownership.field_copies.placed);
        let declarations = ModuleDeclarations::new(program, plan.items.by_module());
        plan.emitted_modules = declarations.walked_modules();
        let bodies = declarations.bodies();
        plan.collect_trait_uses(bodies);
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

    fn choose_main_body_name(&self) -> Option<String> {
        let main = self.definition(self.entry.function()?)?;
        (self.program.declarations.types().enums()).result_error(&main.value.ty)?;
        let taken: BTreeSet<String> = self
            .reach
            .reached
            .iter()
            .filter(|binding| !self.entry.is(**binding))
            .filter(|binding| !self.program.synthetic_bindings.contains(*binding))
            .map(|binding| self.item_info(*binding))
            .filter(|info| info.module == self.program.entry)
            .map(|info| info.name)
            .collect();
        let mut name = "main_body".to_string();
        while taken.contains(&name) {
            name.push('_');
        }
        Some(name)
    }

    pub fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.definitions.definition(binding)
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

    pub fn trait_module(&self, binding: BindingId) -> Option<ModuleId> {
        let traits = &self.program.declarations.traits();
        traits
            .definitions()
            .iter()
            .find(|trait_definition| trait_definition.binding == binding)
            .map(|trait_definition| trait_definition.module)
    }

    pub fn trait_uses(&self, module: ModuleId) -> Option<&BTreeSet<BindingId>> {
        self.trait_uses.get(&module)
    }

    pub fn uses_trait(&self, module: ModuleId, binding: BindingId) -> bool {
        self.trait_uses
            .get(&module)
            .is_some_and(|uses| uses.contains(&binding))
    }

    fn collect_trait_uses(&mut self, bodies: Vec<(ModuleId, BindingId)>) {
        for (module, body) in bodies {
            let Some(definition) = self.definition(body) else {
                continue;
            };
            let mut found = BTreeSet::new();
            TraitUseSearch::new(self.program).collect(&definition.value, &mut found);
            if !found.is_empty() {
                self.trait_uses.entry(module).or_default().extend(found);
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

    fn assign_items(&mut self) -> Result<(), Diagnostics> {
        let mut taken: FxHashMap<(ModuleId, String), BindingId> = FxHashMap::default();
        let mut diagnostics = Diagnostics::default();
        for binding in self.entry_and_written_items_first() {
            let info = self.item_info(binding);
            let key = (info.module, info.name.clone());
            match taken
                .get(&key)
                .copied()
                .or_else(|| self.shadowed_rust_type(&info))
            {
                Some(other) if self.yields_name(binding, other) => {
                    let renamed = Self::next_free_name(info, &taken);
                    self.claim(&mut taken, binding, renamed);
                }
                Some(other) => diagnostics.push(self.collision(&info.name, other, binding)),
                None => self.claim(&mut taken, binding, info),
            }
        }
        diagnostics.into_result(())
    }

    fn yields_name(&self, binding: BindingId, holder: BindingId) -> bool {
        self.entry.is(holder) || self.program.bindings.origin(binding).is_introduced()
    }

    fn entry_and_written_items_first(&self) -> Vec<BindingId> {
        let (introduced, written): (Vec<BindingId>, Vec<BindingId>) = self
            .reach
            .reached
            .iter()
            .copied()
            .filter(|binding| !self.entry.is(*binding))
            .filter(|binding| !self.program.synthetic_bindings.contains(binding))
            .partition(|binding| self.program.bindings.origin(*binding).is_introduced());
        let copies = &self.program.ownership.field_copies.placed;
        let (copied, constructors): (Vec<BindingId>, Vec<BindingId>) =
            (introduced.into_iter()).partition(|binding| copies.rust_name(*binding).is_some());
        self.entry
            .function()
            .into_iter()
            .chain(written)
            .chain(constructors)
            .chain(copied)
            .collect()
    }

    fn claim(
        &mut self,
        taken: &mut FxHashMap<(ModuleId, String), BindingId>,
        binding: BindingId,
        info: ItemInfo,
    ) {
        taken.insert((info.module, info.name.clone()), binding);
        self.items.insert(binding, info);
    }

    fn next_free_name(
        info: ItemInfo,
        taken: &FxHashMap<(ModuleId, String), BindingId>,
    ) -> ItemInfo {
        let separator = Self::rename_separator(&info);
        let name = (Self::FIRST_RENAME_SUFFIX..)
            .map(|suffix| format!("{}{separator}{suffix}", info.name))
            .find(|candidate| !taken.contains_key(&(info.module, candidate.clone())))
            .expect("an unbounded range holds a free name");
        ItemInfo { name, ..info }
    }

    fn rename_separator(info: &ItemInfo) -> &'static str {
        if matches!(info.kind, ItemKind::Struct | ItemKind::Enum) {
            ""
        } else {
            "_"
        }
    }

    fn shadowed_rust_type(&self, info: &ItemInfo) -> Option<BindingId> {
        let is_type = matches!(info.kind, ItemKind::Struct | ItemKind::Enum);
        let rust_types = self.program.declarations.types().rust_types();
        self.reach.used_rust_types.iter().copied().find(|binding| {
            is_type
                && rust_types
                    .get(*binding)
                    .is_some_and(|rust_type| rust_type.leading_name() == info.name)
        })
    }

    fn item_info(&self, binding: BindingId) -> ItemInfo {
        let name = self.program.bindings.get(binding).name();
        let (module, kind) = match self.definitions.entry(binding) {
            Some(entry) => (entry.module, self.definition_kind(entry.definition)),
            None => (
                self.reach.type_modules[&binding],
                self.named_type_kind(binding),
            ),
        };
        let rust_name = match (kind, self.entry.is(binding), self.entry.body_name()) {
            (ItemKind::Function, true, Some(body)) => body.to_string(),
            (ItemKind::Function, true, None) => Self::ENTRY_RUST_NAME.to_string(),
            (ItemKind::Function, ..) => {
                let copies = &self.program.ownership.field_copies.placed;
                (copies.rust_name(binding)).map_or_else(|| NameMangler::value(name), str::to_string)
            }
            (ItemKind::Const | ItemKind::Static, ..) => NameMangler::constant(name),
            (ItemKind::Struct | ItemKind::Enum, ..) => NameMangler::type_name(name),
        };
        ItemInfo {
            module,
            name: rust_name,
            kind,
            visibility: self.visibilities.of(binding),
        }
    }

    fn named_type_kind(&self, binding: BindingId) -> ItemKind {
        match self.program.declarations.types().enums().get(binding) {
            Some(_) => ItemKind::Enum,
            None => ItemKind::Struct,
        }
    }

    fn definition_kind(&self, definition: &TypedDefinition) -> ItemKind {
        match &definition.value.kind {
            TypedExprKind::Fn(_) => ItemKind::Function,
            _ if self.definitions.is_const_evaluable(&definition.value) => ItemKind::Const,
            _ => ItemKind::Static,
        }
    }

    fn collision(&self, rust_name: &str, first: BindingId, second: BindingId) -> Diagnostic {
        let first_info = self.program.bindings.get(first);
        let second_info = self.program.bindings.get(second);
        let span = second_info
            .span()
            .or(first_info.span())
            .expect("user definitions have spans");
        EmitProblems::name_collision(
            rust_name,
            first_info.name(),
            second_info.name(),
            span,
            first_info.span(),
        )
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

    #[test]
    fn a_module_records_trait_uses_only_when_its_bodies_use_a_trait() {
        let fixture = ModuleWalkFixture::printing();
        let plan = fixture.plan();
        let modules = fixture.program.modules.iter();
        assert!(
            modules
                .filter_map(|module| plan.trait_uses(module.id))
                .all(|uses| !uses.is_empty())
        );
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
