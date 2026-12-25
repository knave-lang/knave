mod mentioned_generics;

use std::cell::{OnceCell, RefCell};

use rustc_hash::{FxHashMap, FxHashSet};

use super::definition_table::DefinitionTable;
use super::held_types_walk::{CalleeHeldTypes, HeldTypesWalk, RecordedHeld};
use super::ty::{GenericId, Type};
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use crate::core::BindingId;

pub use mentioned_generics::MentionedGenerics;

pub type CheckedParameters<'p> = dyn Fn(BindingId) -> Option<Vec<Type>> + 'p;

pub struct HeldGenerics<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    checked_parameters: &'p CheckedParameters<'p>,
    rewritten_parameters: &'p FxHashMap<BindingId, Vec<Type>>,
    owners: OnceCell<FxHashMap<GenericId, BindingId>>,
    held: RefCell<FxHashMap<BindingId, Vec<Type>>>,
}

impl<'p> HeldGenerics<'p> {
    pub fn new(
        program: &'p TypedProgram,
        checked_parameters: &'p CheckedParameters<'p>,
        rewritten_parameters: &'p FxHashMap<BindingId, Vec<Type>>,
    ) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            checked_parameters,
            rewritten_parameters,
            owners: OnceCell::new(),
            held: RefCell::default(),
        }
    }

    pub fn holds(&self, generic: GenericId) -> bool {
        let Some(owner) = self.owners().get(&generic).copied() else {
            return false;
        };
        self.record_callees_first(owner);
        let held = self.held.borrow();
        (held.get(&owner).into_iter().flatten()).any(|held| *held == Type::Generic(generic))
    }

    fn owners(&self) -> &FxHashMap<GenericId, BindingId> {
        self.owners.get_or_init(|| {
            (self.program.modules.iter())
                .flat_map(|module| &module.definitions)
                .flat_map(|definition| {
                    (definition.scheme.params.iter()).map(|param| (param.id, definition.binding))
                })
                .collect()
        })
    }

    fn record_callees_first(&self, root: BindingId) {
        let mut visited = FxHashSet::default();
        let mut pending = vec![(root, false)];
        while let Some((function, callees_done)) = pending.pop() {
            if self.held.borrow().contains_key(&function) {
                continue;
            }
            if callees_done {
                let held = self.held_in(function);
                self.held.borrow_mut().insert(function, held);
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

    fn callees(&self, function: BindingId) -> Vec<BindingId> {
        let mut callees = Vec::new();
        if let Some(definition) = self.definitions.definition(function) {
            Self::collect_callees(&definition.value, &mut callees);
        }
        callees.retain(|callee| self.signature(*callee).is_some());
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

    fn held_in(&self, function: BindingId) -> Vec<Type> {
        let Some(definition) = self.definitions.definition(function) else {
            return Vec::new();
        };
        HeldTypesWalk::held_in(self, &definition.value).into_types()
    }

    fn signature(&self, function: BindingId) -> Option<Type> {
        let definition = self.definitions.definition(function)?;
        if definition.scheme.params.is_empty() {
            return None;
        }
        let Type::Function(kind, _, result) = &definition.scheme.body else {
            return Some(definition.scheme.body.clone());
        };
        let parameters = (self.checked_parameters)(function)?;
        Some(Type::Function(*kind, parameters, result.clone()))
    }
}

impl CalleeHeldTypes for HeldGenerics<'_> {
    fn read(&self, global_type: &Type) -> Type {
        global_type.clone()
    }

    fn recorded(&self, callee: BindingId) -> Option<RecordedHeld> {
        let held = self.held.borrow().get(&callee)?.clone();
        Some(RecordedHeld {
            signature: self.signature(callee)?,
            held,
        })
    }

    fn rewritten_parameters(&self, callee: BindingId) -> Option<&[Type]> {
        self.rewritten_parameters.get(&callee).map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::HeldGenerics;
    use crate::core::BindingId;
    use crate::types::{GenericId, Type, TypedProgram, TypedSource};

    struct HeldFixture {
        source: TypedSource,
        program: TypedProgram,
    }

    impl HeldFixture {
        const SOURCE: &str = "
            (type fallback-count (where (a) (fn ((ref a) (option a)) i64)))
            (defn fallback-count (sample fallback) 1)
            (type count-any (where (a) (fn ((ref a)) i64)))
            (defn count-any (sample) (fallback-count sample none))
            (type touch (where (a) (fn ((ref a)) i64)))
            (defn touch (sample) 0)
            (type count-again (where (a) (fn ((ref a)) i64)))
            (defn count-again (sample) (count-any sample))
            (type take-one (where (a) (fn (a) i64)))
            (defn take-one (item) 0)
            (type give-one (where (a) (fn (a) i64)))
            (defn give-one (item) (take-one item))
            (defn main ()
              (println (count-again 3))
              (println (give-one 3))
              (println (touch 3)))";
        const UNOWNED: usize = 1_000_000;

        fn new() -> Self {
            let source = TypedSource::expand(Self::SOURCE);
            let program = source.typed();
            Self { source, program }
        }

        fn generic_of(&self, name: &str) -> GenericId {
            let binding = self.source.binding_named(name);
            let definition = (self.program.modules.iter())
                .flat_map(|module| &module.definitions)
                .find(|definition| definition.binding == binding)
                .expect("the fixture defines the function");
            definition.scheme.params[0].id
        }

        fn holds(&self, generic: GenericId) -> bool {
            self.holds_when_rewritten(generic, &FxHashMap::default())
        }

        fn holds_when_rewritten(
            &self,
            generic: GenericId,
            rewritten: &FxHashMap<BindingId, Vec<Type>>,
        ) -> bool {
            let checked_parameters = |function: BindingId| self.checked_parameters(function);
            HeldGenerics::new(&self.program, &checked_parameters, rewritten).holds(generic)
        }

        fn checked_parameters(&self, function: BindingId) -> Option<Vec<Type>> {
            (self.program.modules.iter())
                .flat_map(|module| &module.definitions)
                .find(|definition| definition.binding == function)
                .and_then(|definition| definition.scheme.body.parameters().map(<[Type]>::to_vec))
        }
    }

    #[test]
    fn a_generic_passed_on_to_a_stored_parameter_is_held() {
        let fixture = HeldFixture::new();
        assert!(fixture.holds(fixture.generic_of("count-any")));
    }

    #[test]
    fn a_generic_only_borrowed_is_not_held() {
        let fixture = HeldFixture::new();
        assert!(!fixture.holds(fixture.generic_of("touch")));
    }

    #[test]
    fn a_generic_no_definition_owns_is_not_held() {
        let fixture = HeldFixture::new();
        assert!(!fixture.holds(GenericId::new(HeldFixture::UNOWNED)));
    }

    #[test]
    fn a_generic_that_only_a_callee_of_a_callee_stores_is_held() {
        let fixture = HeldFixture::new();
        assert!(fixture.holds(fixture.generic_of("count-again")));
    }

    #[test]
    fn a_generic_passed_by_value_to_a_rewritten_parameter_is_held() {
        let fixture = HeldFixture::new();
        let taken = Type::Generic(fixture.generic_of("take-one"));
        let rewritten =
            FxHashMap::from_iter([(fixture.source.binding_named("take-one"), vec![taken])]);
        assert!(fixture.holds_when_rewritten(fixture.generic_of("give-one"), &rewritten));
    }
}
