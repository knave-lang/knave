use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::aliases::LetAliases;
use super::callers::Callers;
use super::held::{HeldClosures, RustTemplates};
use super::problems::{FunctionStorage, OwnershipProblems};
use super::slots::DeclaredSlots;
use super::subtree::Subtree;
use super::worklist::Worklist;
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::{
    FieldOrder, PassedCall, Type, TypedArgument, TypedDefinition, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct StoredClosures<'p> {
    program: &'p TypedProgram,
    storing: StoringParameters,
    kept: DefinitionStores<'p>,
    templates: RustTemplates,
    definitions: Vec<DefinitionTree<'p>>,
}

impl<'p> StoredClosures<'p> {
    pub fn check(program: &mut TypedProgram) -> Vec<Diagnostic> {
        let (diagnostics, stored) = {
            let program = &*program;
            let slots = FunctionSlots::new(program);
            let definitions = DefinitionTree::all_in(program);
            let templates = RustTemplates::of(program);
            let (storing, kept) = StoringSearch::new(&definitions, &slots, &templates).run();
            let closures = StoredClosures {
                program,
                storing,
                kept,
                templates,
                definitions,
            };
            (closures.diagnostics(), closures.stored_parameters())
        };
        program.ownership.stored_function_parameters = stored;
        diagnostics
    }

    fn diagnostics(&self) -> Vec<Diagnostic> {
        self.definitions
            .iter()
            .flat_map(|definition| self.capturing_stores(definition))
            .collect()
    }

    fn stored_parameters(&self) -> FxHashSet<BindingId> {
        self.definitions
            .iter()
            .flat_map(DefinitionTree::functions)
            .flat_map(|(function, lambda)| {
                lambda
                    .params
                    .iter()
                    .enumerate()
                    .filter_map(move |(position, param)| {
                        self.storing
                            .stores(function, position)
                            .then_some(param.binding)
                    })
            })
            .collect()
    }

    fn capturing_stores(&self, definition: &DefinitionTree) -> Vec<Diagnostic> {
        let mut reported_closures = FxHashSet::default();
        let held = HeldClosures::new(&definition.aliases, &self.templates);
        self.kept
            .of(definition)
            .iter()
            .flat_map(|store| store.closures(&held))
            .filter(|store| reported_closures.insert(store.value.span))
            .filter_map(|store| self.capturing_store(store))
            .collect()
    }

    fn capturing_store(&self, store: Store) -> Option<Diagnostic> {
        let captured = Subtree::first_capture(store.value)?;
        Some(OwnershipProblems::capturing_function_field(
            store.value.span,
            self.program.bindings.get(captured).name(),
            &store.slot.storage,
            store.slot.declared,
        ))
    }
}

struct DefinitionTree<'e> {
    function: BindingId,
    lambda: Option<&'e TypedLambda>,
    local_functions: Vec<(BindingId, &'e TypedLambda)>,
    expressions: Vec<&'e TypedExpr>,
    aliases: LetAliases<'e>,
}

impl<'e> DefinitionTree<'e> {
    fn all_in(program: &'e TypedProgram) -> Vec<Self> {
        program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .map(Self::of)
            .collect()
    }

    fn by_function(definitions: &[Self]) -> FxHashMap<BindingId, &Self> {
        definitions
            .iter()
            .map(|definition| (definition.function, definition))
            .collect()
    }

    fn callers(definitions: &[Self]) -> Callers {
        let mut callers = Callers::default();
        for definition in definitions {
            callers.record(definition.function, &definition.callees());
        }
        callers
    }

    fn of(definition: &'e TypedDefinition) -> Self {
        let expressions = Subtree::of(&definition.value);
        Self {
            function: definition.binding,
            lambda: match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda),
                _ => None,
            },
            aliases: LetAliases::in_expressions(&expressions),
            local_functions: LetAliases::functions_in(&expressions),
            expressions,
        }
    }

    fn stores(&self, slots: &FunctionSlots, storing: &StoringParameters) -> Vec<Store<'e>> {
        self.expressions
            .iter()
            .flat_map(|expr| Store::all_in(expr, slots, storing))
            .map(|store| store.through(&self.aliases))
            .collect()
    }

    fn callees(&self) -> FxHashSet<BindingId> {
        self.expressions
            .iter()
            .filter_map(|expr| PassedCall::of(expr))
            .filter_map(|call| Store::named_function(call.callee))
            .collect()
    }

    fn functions(&self) -> Vec<(BindingId, &'e TypedLambda)> {
        self.lambda
            .map(|lambda| (self.function, lambda))
            .into_iter()
            .chain(self.local_functions.iter().copied())
            .collect()
    }
}

#[derive(Clone)]
struct FunctionSlot {
    storage: FunctionStorage,
    declared: Span,
}

struct FunctionSlots<'p> {
    declared: DeclaredSlots<'p>,
}

impl<'p> FunctionSlots<'p> {
    fn new(program: &'p TypedProgram) -> Self {
        Self {
            declared: DeclaredSlots::new(program),
        }
    }

    fn field(&self, owner: BindingId, label: &FieldLabel) -> Option<FunctionSlot> {
        let slot = self.declared.field(owner, label)?;
        if !slot.declared.holds_function() {
            return None;
        }
        Some(FunctionSlot {
            storage: FunctionStorage::Field(Rc::clone(slot.name)),
            declared: slot.function_span,
        })
    }

    fn payload(&self, variant: BindingId, position: usize) -> Option<FunctionSlot> {
        let slot = self.declared.payload(variant, position)?;
        if !slot.declared.holds_function() {
            return None;
        }
        Some(FunctionSlot {
            storage: FunctionStorage::Payload(Rc::clone(slot.name)),
            declared: slot.function_span,
        })
    }
}

struct Store<'e> {
    value: &'e TypedExpr,
    slot: FunctionSlot,
}

impl<'e> Store<'e> {
    fn all_in(
        expr: &'e TypedExpr,
        slots: &FunctionSlots,
        storing: &StoringParameters,
    ) -> Vec<Self> {
        match &expr.kind {
            TypedExprKind::Struct(
                TypedStructExpr::New(owner, fields) | TypedStructExpr::Update(owner, _, fields),
            ) => Self::fields(*owner, fields, slots),
            TypedExprKind::Variant(variant, payloads, order) => {
                Self::payloads(*variant, payloads, order, slots)
            }
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                Self::arguments(callee, arguments, storing)
            }
            _ => Vec::new(),
        }
    }

    fn fields(
        owner: BindingId,
        fields: &'e [(FieldLabel, TypedExpr)],
        slots: &FunctionSlots,
    ) -> Vec<Self> {
        fields
            .iter()
            .filter_map(|(label, value)| Some(Self::new(value, slots.field(owner, label)?)))
            .collect()
    }

    fn payloads(
        variant: BindingId,
        payloads: &'e [TypedExpr],
        order: &FieldOrder,
        slots: &FunctionSlots,
    ) -> Vec<Self> {
        payloads
            .iter()
            .enumerate()
            .filter_map(|(written, value)| {
                let slot = slots.payload(variant, order.field_of(written))?;
                Some(Self::new(value, slot))
            })
            .collect()
    }

    fn arguments(
        callee: &TypedExpr,
        arguments: &'e [TypedArgument],
        storing: &StoringParameters,
    ) -> Vec<Self> {
        let Some(function) = Self::named_function(callee) else {
            return Vec::new();
        };
        arguments
            .iter()
            .enumerate()
            .filter_map(|(position, argument)| {
                Some(Self::new(
                    &argument.value,
                    storing.slot(function, position)?,
                ))
            })
            .collect()
    }

    fn named_function(callee: &TypedExpr) -> Option<BindingId> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function) | TypedLeaf::Local(function)) => {
                Some(function)
            }
            _ => None,
        }
    }

    fn new(value: &'e TypedExpr, slot: FunctionSlot) -> Self {
        Self { value, slot }
    }

    fn closures(&self, held: &HeldClosures<'_, 'e>) -> Vec<Self> {
        self.spread(held.in_value(self.value))
    }

    fn leaves(&self, held: &HeldClosures<'_, 'e>) -> Vec<Self> {
        self.spread(held.leaves_of(self.value))
    }

    fn spread(&self, values: Vec<&'e TypedExpr>) -> Vec<Self> {
        values
            .into_iter()
            .map(|value| Self::new(value, self.slot.clone()))
            .collect()
    }

    fn through(self, aliases: &LetAliases<'e>) -> Self {
        Self {
            value: aliases.resolve(self.value),
            slot: self.slot,
        }
    }
}

struct StoringSearch<'d, 'e> {
    definitions: &'d [DefinitionTree<'e>],
    slots: &'d FunctionSlots<'d>,
    templates: &'d RustTemplates,
    storing: StoringParameters,
    kept: DefinitionStores<'e>,
}

impl<'d, 'e> StoringSearch<'d, 'e> {
    fn new(
        definitions: &'d [DefinitionTree<'e>],
        slots: &'d FunctionSlots<'d>,
        templates: &'d RustTemplates,
    ) -> Self {
        Self {
            definitions,
            slots,
            templates,
            storing: StoringParameters::default(),
            kept: DefinitionStores::default(),
        }
    }

    fn run(mut self) -> (StoringParameters, DefinitionStores<'e>) {
        let definitions = self.definitions;
        let grown: Vec<BindingId> = definitions
            .iter()
            .flat_map(|definition| self.visit(definition))
            .collect();
        if !grown.is_empty() {
            self.revisit_callers(grown);
        }
        (self.storing, self.kept)
    }

    fn revisit_callers(&mut self, grown: Vec<BindingId>) {
        let by_function = DefinitionTree::by_function(self.definitions);
        let callers = DefinitionTree::callers(self.definitions);
        let mut pending = Worklist::of(callers.of_functions(&grown).into_iter());
        while let Some(definition) = pending.pop() {
            let grown = self.visit(by_function[&definition]);
            pending.extend(callers.of_functions(&grown));
        }
    }

    fn visit(&mut self, definition: &DefinitionTree<'e>) -> Vec<BindingId> {
        let stores = definition.stores(self.slots, &self.storing);
        if stores.is_empty() {
            return Vec::new();
        }
        let found = self
            .storing
            .parameter_stores(definition, &stores, self.templates);
        self.kept.keep(definition, stores);
        self.storing.add(found)
    }
}

#[derive(Default)]
struct DefinitionStores<'e> {
    stores: FxHashMap<BindingId, Vec<Store<'e>>>,
}

impl<'e> DefinitionStores<'e> {
    fn keep(&mut self, definition: &DefinitionTree<'e>, stores: Vec<Store<'e>>) {
        self.stores.insert(definition.function, stores);
    }

    fn of(&self, definition: &DefinitionTree<'e>) -> &[Store<'e>] {
        self.stores
            .get(&definition.function)
            .map_or(&[], Vec::as_slice)
    }
}

#[derive(Default)]
struct StoringParameters {
    slots: FxHashMap<(BindingId, usize), FunctionSlot>,
}

impl StoringParameters {
    fn slot(&self, function: BindingId, position: usize) -> Option<FunctionSlot> {
        self.slots.get(&(function, position)).cloned()
    }

    fn stores(&self, function: BindingId, position: usize) -> bool {
        self.slots.contains_key(&(function, position))
    }

    fn add(&mut self, found: Vec<((BindingId, usize), FunctionSlot)>) -> Vec<BindingId> {
        let added: Vec<((BindingId, usize), FunctionSlot)> = found
            .into_iter()
            .filter(|(key, _)| !self.slots.contains_key(key))
            .collect();
        let grown = added.iter().map(|((function, _), _)| *function).collect();
        self.slots.extend(added);
        grown
    }

    fn parameter_stores<'e>(
        &self,
        definition: &DefinitionTree<'e>,
        stores: &[Store<'e>],
        templates: &RustTemplates,
    ) -> Vec<((BindingId, usize), FunctionSlot)> {
        let held = HeldClosures::new(&definition.aliases, templates);
        let positions: FxHashMap<BindingId, (BindingId, usize)> = definition
            .functions()
            .into_iter()
            .flat_map(|(function, lambda)| {
                lambda
                    .params
                    .iter()
                    .enumerate()
                    .map(move |(position, param)| (param.binding, (function, position)))
            })
            .collect();
        stores
            .iter()
            .flat_map(|store| store.leaves(&held))
            .filter(|store| matches!(store.value.ty, Type::Function(..)))
            .filter_map(|store| {
                let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = store.value.kind else {
                    return None;
                };
                Some((*positions.get(&binding)?, store.slot))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::StoredClosures;
    use crate::types::TypedSource;

    struct StoredFixture;

    impl StoredFixture {
        const RELAY_BEFORE_STORE: &str = "
            (defstruct spare
              :maker (fn () i64))
            (defn relay (handed) (wrap handed))
            (defn wrap (kept) (->spare :maker kept))
            (defn count-doors () 4)
            (defn main () (println ((:maker (relay count-doors)))))";

        const TWO_RELAYS_BEFORE_STORE: &str = "
            (defstruct spare
              :maker (fn () i64))
            (defn outer (given) (relay given))
            (defn relay (handed) (wrap handed))
            (defn wrap (kept) (->spare :maker kept))
            (defn count-doors () 4)
            (defn main () (println ((:maker (outer count-doors)))))";

        fn stores_parameter(source: &str, parameter: &str) -> bool {
            let mut program = TypedSource::expand(source).typed();
            StoredClosures::check(&mut program);
            program
                .ownership
                .stored_function_parameters
                .iter()
                .any(|binding| program.bindings.get(*binding).name() == parameter)
        }
    }

    #[test]
    fn a_caller_defined_before_its_storing_callee_stores_its_parameter() {
        assert!(StoredFixture::stores_parameter(
            StoredFixture::RELAY_BEFORE_STORE,
            "handed"
        ));
    }

    #[test]
    fn a_caller_two_calls_before_its_storing_callee_stores_its_parameter() {
        assert!(StoredFixture::stores_parameter(
            StoredFixture::TWO_RELAYS_BEFORE_STORE,
            "given"
        ));
    }
}
