use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use super::generic_constructors::GenericConstructors;
use super::generic_definitions::GenericDefinitions;
use crate::core::BindingId;
use crate::expand::Program;
use crate::source::Span;
use crate::types::endless_instantiation::{ImplArgumentSearch, ImplArguments};
use crate::types::function_uses::{
    DefinitionUses, FunctionUses, PassingWriter, UseKind, UseResolution, UseSite,
};
use crate::types::graph::DefinitionGraph;
use crate::types::instantiation_target::InstantiationTarget;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{
    TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};
use crate::types::written_signatures::WrittenSignatures;

#[derive(Default)]
pub struct InstantiationReport {
    uses: DefinitionUses,
    substitutions: FxHashMap<BindingId, FxHashMap<GenericId, Type>>,
    impl_arguments: ImplArguments,
    generic_constructors: GenericConstructors,
    generic_definitions: GenericDefinitions,
}

impl InstantiationReport {
    pub fn of(program: &Program, graph: &DefinitionGraph, typed: &TypedProgram) -> Self {
        let targets = InstantiationTarget::all_of(typed, &WrittenSignatures::of(program));
        let groups = graph.component_indexes();
        let (sites, generic_constructors) =
            UseCollection::new(typed, &targets, &groups).collected();
        let entries = Self::entries(targets, sites);
        let (entries, substitutions) = UseResolution::new(entries).resolve(graph);
        Self {
            uses: DefinitionUses::new(entries),
            generic_constructors: generic_constructors.unless_refused(&substitutions),
            substitutions,
            impl_arguments: ImplArgumentSearch::new(typed).for_field_readers(),
            generic_definitions: GenericDefinitions::of_reached(typed),
        }
    }

    pub fn uses(&self) -> &DefinitionUses {
        &self.uses
    }

    pub fn one_type(&self, binding: BindingId) -> Option<FxHashMap<GenericId, Type>> {
        self.substitutions.get(&binding).cloned()
    }

    pub fn one_types(&self) -> FxHashMap<GenericId, Type> {
        let substitutions = self.substitutions.values().flatten();
        substitutions
            .map(|(generic, ty)| (*generic, ty.clone()))
            .collect()
    }

    pub(in crate::types) fn impl_arguments(&self) -> &ImplArguments {
        &self.impl_arguments
    }

    pub(in crate::types) fn generic_definitions(&self) -> &GenericDefinitions {
        &self.generic_definitions
    }

    fn entries(
        targets: FxHashMap<BindingId, InstantiationTarget>,
        mut sites: FxHashMap<BindingId, Vec<UseSite>>,
    ) -> BTreeMap<BindingId, FunctionUses> {
        (targets.into_iter())
            .map(|(binding, target)| {
                let used_at = sites.remove(&binding).unwrap_or_default();
                (binding, FunctionUses::new(target, used_at))
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
struct UsingCode {
    definition: BindingId,
    writer: PassingWriter,
}

impl UsingCode {
    fn of_definition(definition: BindingId) -> Self {
        Self {
            definition,
            writer: PassingWriter::default(),
        }
    }

    fn written_by(self, writer: PassingWriter) -> Self {
        Self { writer, ..self }
    }
}

struct UseCollection<'t> {
    typed: &'t TypedProgram,
    targets: &'t FxHashMap<BindingId, InstantiationTarget>,
    groups: &'t FxHashMap<BindingId, usize>,
    sites: FxHashMap<BindingId, Vec<UseSite>>,
    constructors: GenericConstructors,
}

impl<'t> UseCollection<'t> {
    fn new(
        typed: &'t TypedProgram,
        targets: &'t FxHashMap<BindingId, InstantiationTarget>,
        groups: &'t FxHashMap<BindingId, usize>,
    ) -> Self {
        Self {
            typed,
            targets,
            groups,
            sites: FxHashMap::default(),
            constructors: GenericConstructors::among(typed),
        }
    }

    fn collected(mut self) -> (FxHashMap<BindingId, Vec<UseSite>>, GenericConstructors) {
        for definition in ProgramDefinitions::new(self.typed).reached() {
            let operands = self.typed.type_texts.operands_of(definition.binding);
            for checked in std::iter::once(&definition.value)
                .chain(operands.iter().map(|operand| &operand.value))
            {
                self.expr(checked, UsingCode::of_definition(definition.binding));
            }
        }
        (self.sites, self.constructors)
    }

    fn expr(&mut self, expr: &TypedExpr, code: UsingCode) {
        if let TypedExprKind::Call(callee, arguments) = &expr.kind {
            let code = code.written_by(code.writer.within(expr));
            self.callee(callee, code, expr.span);
            self.constructors.record_call(callee, arguments);
            for argument in arguments {
                self.expr(&argument.value, code);
            }
            return;
        }
        if let Some(named) = expr.function_value() {
            let site = UseSite {
                enclosing: code.definition,
                span: expr.span,
                passing_expansion: code.writer.expansion(),
                actual: named.ty.clone(),
                kind: UseKind::Value,
            };
            self.record(named.binding, site);
            return;
        }
        self.parts(expr, code);
    }

    fn parts(&mut self, expr: &TypedExpr, code: UsingCode) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, code),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block, code),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.expr(&matched.value, code);
                for arm in &matched.arms {
                    self.block(&arm.body, code);
                }
            }
            _ => {
                for child in expr.children() {
                    self.expr(child, code);
                }
            }
        }
    }

    fn block(&mut self, block: &TypedBlock, code: UsingCode) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    let writer = PassingWriter::of_value_bound_to(binder);
                    self.expr(value, code.written_by(writer));
                }
                TypedBodyItem::Expr(value) => self.expr(value, code),
            }
        }
    }

    fn callee(&mut self, callee: &TypedExpr, code: UsingCode, call: Span) {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                let site = UseSite {
                    enclosing: code.definition,
                    span: call,
                    passing_expansion: code.writer.expansion(),
                    actual: callee.ty.clone(),
                    kind: UseKind::Call,
                };
                self.record(*binding, site);
            }
            _ => self.expr(callee, code),
        }
    }

    fn record(&mut self, function: BindingId, site: UseSite) {
        let target = self
            .typed
            .ownership
            .field_copies
            .started()
            .reader_of(function);
        if self.groups.get(&site.enclosing) == self.groups.get(&target) {
            return;
        }
        if self.targets.contains_key(&target) {
            self.sites.entry(target).or_default().push(site);
        }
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
        for (binding, entry) in report.uses().iter() {
            if let Some(mut substitution) = report.one_type(binding) {
                let constructors = &report.generic_constructors;
                substitution.retain(|param, ty| !constructors.stay_generic(binding, *param, ty));
                pinning.pin(binding, entry, &substitution);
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
            .filter(|(generic, _)| entry.target().literals().contains(**generic))
            .map(|(generic, ty)| (*generic, ty.clone()))
            .collect();
        self.pins
            .insert(binding, entry.target().instantiated(substitution));
        self.literal_pins
            .insert(binding, entry.target().instantiated(&literal_substitution));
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
    use crate::typed_fixtures::TypedSource;
    use crate::types::{DefinitionGraph, GenericId, Type};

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
            (defn spare (x) x)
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

    #[test]
    fn a_function_without_a_caller_has_no_uses() {
        let source = ChainFixture::new().source;
        let program = source.program();
        let graph = DefinitionGraph::of(program);
        let report = InstantiationReport::of(program, &graph, &source.check(&graph));
        assert!(report.uses().has_none_of(source.binding_named("spare")));
        assert!(!report.uses().has_none_of(source.binding_named("inner")));
    }
}
