use rustc_hash::{FxHashMap, FxHashSet};

use super::binding::GenericBinding;
use super::definition_table::DefinitionTable;
use super::held_unknowns::HeldUnknowns;
use super::ty::{GenericId, Type};
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use crate::core::BindingId;

pub struct HeldGenerics {
    generics: FxHashSet<GenericId>,
}

struct ProgramHeldWalk<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    held: FxHashMap<BindingId, Vec<Type>>,
}

impl HeldGenerics {
    pub fn of(program: &TypedProgram) -> Self {
        Self {
            generics: ProgramHeldWalk::new(program).generics(),
        }
    }

    pub fn contains(&self, generic: GenericId) -> bool {
        self.generics.contains(&generic)
    }
}

impl<'p> ProgramHeldWalk<'p> {
    fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            held: FxHashMap::default(),
        }
    }

    fn generics(mut self) -> FxHashSet<GenericId> {
        let mut generics = FxHashSet::default();
        for function in self.callees_first() {
            if !self.is_generic(function) {
                continue;
            }
            let held = self.held_in(function);
            generics.extend(held.generics());
            self.held.insert(function, held.into_types());
        }
        generics
    }

    fn is_generic(&self, function: BindingId) -> bool {
        (self.definitions.definition(function))
            .is_some_and(|definition| !definition.scheme.params.is_empty())
    }

    fn callees_first(&self) -> Vec<BindingId> {
        let mut order = Vec::new();
        let mut visited = FxHashSet::default();
        let functions = (self.program.modules.iter())
            .flat_map(|module| &module.definitions)
            .map(|definition| definition.binding);
        for root in functions {
            let mut pending = vec![(root, false)];
            while let Some((function, callees_done)) = pending.pop() {
                if callees_done {
                    order.push(function);
                } else if visited.insert(function) {
                    pending.push((function, true));
                    pending.extend(
                        self.callees(function)
                            .into_iter()
                            .map(|callee| (callee, false)),
                    );
                }
            }
        }
        order
    }

    fn callees(&self, function: BindingId) -> Vec<BindingId> {
        let mut callees = Vec::new();
        if let Some(definition) = self.definitions.definition(function) {
            Self::collect_callees(&definition.value, &mut callees);
        }
        callees.retain(|callee| self.definitions.definition(*callee).is_some());
        callees
    }

    fn collect_callees(expr: &TypedExpr, callees: &mut Vec<BindingId>) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(callee)) = expr.kind {
            callees.push(callee);
        }
        for child in expr.children() {
            Self::collect_callees(child, callees);
        }
    }

    fn held_in(&self, function: BindingId) -> HeldUnknowns {
        let mut held = HeldUnknowns::default();
        if let Some(definition) = self.definitions.definition(function) {
            self.add_held_in(&definition.value, &mut held);
        }
        held
    }

    fn add_held_in(&self, expr: &TypedExpr, held: &mut HeldUnknowns) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(callee)) = expr.kind {
            held.add_held_by_value(&expr.ty);
            for through in self.held_through(callee, &expr.ty) {
                held.add_held_by_value(&through);
            }
        }
        for child in expr.children() {
            self.add_held_in(child, held);
        }
    }

    fn held_through(&self, callee: BindingId, callee_type: &Type) -> Vec<Type> {
        let (Some(recorded), Some(definition)) =
            (self.held.get(&callee), self.definitions.definition(callee))
        else {
            return Vec::new();
        };
        GenericBinding::of(&definition.scheme.body, callee_type).substitute(recorded)
    }
}
