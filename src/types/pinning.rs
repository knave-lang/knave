use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use super::function_uses::{FunctionUses, UseKind, UseSite};
use super::graph::DefinitionGraph;
use super::instantiation_target::InstantiationTarget;
use super::ty::{GenericId, Type};
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use super::use_resolution::UseResolution;
use super::written_signatures::WrittenSignatures;
use crate::core::BindingId;
use crate::expand::Program;

pub type SitedUse = (BindingId, Option<Type>);

pub struct InstantiationReport {
    entries: BTreeMap<BindingId, FunctionUses>,
    substitutions: FxHashMap<BindingId, FxHashMap<GenericId, Type>>,
}

impl InstantiationReport {
    pub fn of(program: &Program, graph: &DefinitionGraph, typed: &TypedProgram) -> Self {
        let written = WrittenSignatures::of(program);
        let groups = graph.component_indexes();
        let targets = InstantiationTarget::all_of(typed);
        let mut entries = Self::entries(&targets, &written);
        Self::collect_uses(typed, &targets, &groups, &mut entries);
        let substitutions = UseResolution::new(&mut entries).one_types(graph);
        Self {
            entries,
            substitutions,
        }
    }

    pub fn has_no_uses(&self, binding: BindingId) -> bool {
        self.entries
            .get(&binding)
            .is_none_or(|entry| entry.sites.is_empty())
    }

    pub(super) fn uses_of(&self, binding: BindingId) -> Option<&FunctionUses> {
        self.entries.get(&binding)
    }

    pub fn one_type(&self, binding: BindingId) -> Option<FxHashMap<GenericId, Type>> {
        self.substitutions.get(&binding).cloned()
    }

    pub fn sited_uses_of(&self, binding: BindingId, generic: GenericId) -> Vec<SitedUse> {
        let Some((entry, index)) = self.param_of(binding, generic) else {
            return Vec::new();
        };
        let used = entry.uses.iter().map(|used| used.own.types[index].clone());
        let sites = entry.sites.iter().map(|site| site.enclosing);
        sites.zip(used).collect()
    }

    pub fn passed_types_of(&self, binding: BindingId, generic: GenericId) -> Vec<SitedUse> {
        let Some((entry, index)) = self.param_of(binding, generic) else {
            return Vec::new();
        };
        let passed = |site: &UseSite| {
            let types = entry.types_given(&site.actual, site.kind);
            (site.enclosing, types.types[index].clone())
        };
        entry.sites.iter().map(passed).collect()
    }

    fn param_of(&self, binding: BindingId, generic: GenericId) -> Option<(&FunctionUses, usize)> {
        let entry = self.entries.get(&binding)?;
        let index = entry.params.iter().position(|param| *param == generic)?;
        Some((entry, index))
    }

    fn entries(
        targets: &FxHashMap<BindingId, InstantiationTarget>,
        written: &WrittenSignatures,
    ) -> BTreeMap<BindingId, FunctionUses> {
        targets
            .iter()
            .map(|(binding, target)| {
                let entry = FunctionUses {
                    params: target.params.clone(),
                    literal: target.literal.clone(),
                    body: target.body.clone(),
                    sites: Vec::new(),
                    uses: Vec::new(),
                    written: written.contains(*binding),
                };
                (*binding, entry)
            })
            .collect()
    }

    fn collect_uses(
        typed: &TypedProgram,
        targets: &FxHashMap<BindingId, InstantiationTarget>,
        groups: &FxHashMap<BindingId, usize>,
        entries: &mut BTreeMap<BindingId, FunctionUses>,
    ) {
        for module in &typed.modules {
            for definition in &module.definitions {
                let operands = typed.type_texts.operands_of(definition.binding);
                for checked in std::iter::once(&definition.value).chain(operands) {
                    Self::collect_expr(checked, definition.binding, targets, groups, entries);
                }
            }
        }
    }

    fn collect_expr(
        expr: &TypedExpr,
        enclosing: BindingId,
        targets: &FxHashMap<BindingId, InstantiationTarget>,
        groups: &FxHashMap<BindingId, usize>,
        entries: &mut BTreeMap<BindingId, FunctionUses>,
    ) {
        if let TypedExprKind::Call(callee, arguments) = &expr.kind {
            Self::collect_callee(callee, arguments, enclosing, targets, groups, entries);
            return;
        }
        if let Some((binding, actual)) = expr.function_value() {
            let site = UseSite {
                enclosing,
                actual: actual.clone(),
                kind: UseKind::Value,
            };
            Self::record(binding, site, targets, groups, entries);
            return;
        }
        for child in expr.children() {
            Self::collect_expr(child, enclosing, targets, groups, entries);
        }
    }

    fn collect_callee(
        callee: &TypedExpr,
        arguments: &[super::typed::TypedArgument],
        enclosing: BindingId,
        targets: &FxHashMap<BindingId, InstantiationTarget>,
        groups: &FxHashMap<BindingId, usize>,
        entries: &mut BTreeMap<BindingId, FunctionUses>,
    ) {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                let site = UseSite {
                    enclosing,
                    actual: callee.ty.clone(),
                    kind: UseKind::Call,
                };
                Self::record(*binding, site, targets, groups, entries);
            }
            _ => Self::collect_expr(callee, enclosing, targets, groups, entries),
        }
        for argument in arguments {
            Self::collect_expr(&argument.value, enclosing, targets, groups, entries);
        }
    }

    fn record(
        target_binding: BindingId,
        site: UseSite,
        targets: &FxHashMap<BindingId, InstantiationTarget>,
        groups: &FxHashMap<BindingId, usize>,
        entries: &mut BTreeMap<BindingId, FunctionUses>,
    ) {
        if groups.get(&site.enclosing) == groups.get(&target_binding) {
            return;
        }
        if !targets.contains_key(&target_binding) {
            return;
        }
        let entry = entries
            .get_mut(&target_binding)
            .expect("every target has an entry");
        entry.sites.push(site);
    }
}

#[derive(Clone, Default)]
pub struct Pinning {
    pins: FxHashMap<BindingId, Type>,
    literal_pins: FxHashMap<BindingId, Type>,
}

impl Pinning {
    pub fn of(report: &InstantiationReport) -> Self {
        let mut pinning = Self::default();
        for (binding, entry) in &report.entries {
            if let Some(substitution) = report.one_type(*binding) {
                pinning.pin(*binding, entry, &substitution);
            }
        }
        pinning
    }

    fn pin(
        &mut self,
        binding: BindingId,
        entry: &FunctionUses,
        substitution: &FxHashMap<GenericId, Type>,
    ) {
        let literal_substitution = substitution
            .iter()
            .filter(|(generic, _)| entry.is_literal(**generic))
            .map(|(generic, ty)| (*generic, ty.clone()))
            .collect();
        self.pins
            .insert(binding, entry.body.substitute(substitution));
        self.literal_pins
            .insert(binding, entry.body.substitute(&literal_substitution));
    }

    pub fn pins(&self) -> &FxHashMap<BindingId, Type> {
        &self.pins
    }

    pub fn literal_pins(&self) -> &FxHashMap<BindingId, Type> {
        &self.literal_pins
    }

    pub fn is_empty(&self) -> bool {
        self.pins.is_empty()
    }

    pub fn pins_type_parameters(&self) -> bool {
        self.pins != self.literal_pins
    }

    pub fn unknown_to(&self, known: &Pinning) -> Pinning {
        let unknown = |pins: &FxHashMap<BindingId, Type>| {
            pins.iter()
                .filter(|(binding, _)| !known.settles(**binding, &self.pins[*binding]))
                .map(|(binding, ty)| (*binding, ty.clone()))
                .collect()
        };
        Pinning {
            pins: unknown(&self.pins),
            literal_pins: unknown(&self.literal_pins),
        }
    }

    fn settles(&self, binding: BindingId, found: &Type) -> bool {
        (self.pins.get(&binding)).is_some_and(|pin| pin.is_concrete() || !found.is_concrete())
    }

    pub fn extend(&mut self, other: Pinning) {
        self.pins.extend(other.pins);
        self.literal_pins.extend(other.literal_pins);
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::{InstantiationReport, Pinning};
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::{DefinitionGraph, GenericId, Type, TypedSource};

    struct PinFixture;

    impl PinFixture {
        const FUNCTION: BindingId = BindingId::from_index(0);

        fn pinned_to(ty: Type) -> Pinning {
            let pins = FxHashMap::from_iter([(Self::FUNCTION, ty)]);
            Pinning {
                literal_pins: pins.clone(),
                pins,
            }
        }

        fn partial() -> Pinning {
            Self::pinned_to(Type::Generic(GenericId::new(0)))
        }

        fn whole() -> Pinning {
            Self::pinned_to(Type::Primitive(PrimitiveType::U8))
        }
    }

    #[test]
    fn a_pin_unknown_to_the_known_pins_keeps_its_literal_pin() {
        let unknown = PinFixture::whole().unknown_to(&Pinning::default());
        assert_eq!(unknown.literal_pins(), PinFixture::whole().literal_pins());
    }

    #[test]
    fn a_whole_pin_replaces_a_partial_pin() {
        let unknown = PinFixture::whole().unknown_to(&PinFixture::partial());
        assert_eq!(unknown.pins(), PinFixture::whole().pins());
    }

    #[test]
    fn a_partial_pin_does_not_replace_a_partial_pin() {
        let unknown = PinFixture::partial().unknown_to(&PinFixture::partial());
        assert!(unknown.is_empty());
    }

    #[test]
    fn a_whole_pin_stays_as_it_is() {
        let unknown = PinFixture::whole().unknown_to(&PinFixture::whole());
        assert!(unknown.is_empty());
    }

    struct ChainFixture {
        source: TypedSource,
    }

    impl ChainFixture {
        const WRAPPER_CHAIN: &str = "
            (defn inner (x) x)
            (defn middle (x) (inner x))
            (defn outer (x) (middle x))
            (defn main () (println (outer (the u16 1))))";

        fn new() -> Self {
            Self {
                source: TypedSource::expand(Self::WRAPPER_CHAIN),
            }
        }

        fn pinned_after_one_run(&self) -> FxHashSet<String> {
            let program = self.source.program();
            let graph = DefinitionGraph::of(program);
            let typed = self.source.check(&graph);
            let report = InstantiationReport::of(program, &graph, &typed);
            Pinning::of(&report)
                .pins()
                .keys()
                .map(|binding| program.bindings.get(*binding).name().to_string())
                .collect()
        }
    }

    #[test]
    fn one_run_pins_every_wrapper_that_a_pinned_caller_reaches() {
        let pinned = ChainFixture::new().pinned_after_one_run();
        let expected = FxHashSet::from_iter(["inner", "middle", "outer"].map(String::from));
        assert_eq!(pinned, expected);
    }
}
