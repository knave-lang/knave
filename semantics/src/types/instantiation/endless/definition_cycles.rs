use rustc_hash::FxHashMap;

use super::DispatchedMethods;
use crate::core::BindingId;
use crate::types::instantiation::{Implementations, NeedTarget, TemplateBounds};
use crate::types::typed::{TypedExpr, TypedProgram};

#[derive(Clone, Copy)]
enum Visit {
    Entered,
    Left,
}

pub(in crate::types::instantiation) struct DefinitionCycles<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
    dispatched: DispatchedMethods<'p>,
    visits: FxHashMap<BindingId, Visit>,
}

impl<'p> DefinitionCycles<'p> {
    pub(in crate::types::instantiation) fn new(
        program: &'p TypedProgram,
        implementations: &'p Implementations<'p>,
    ) -> Self {
        Self {
            program,
            implementations,
            dispatched: DispatchedMethods::new(program, implementations),
            visits: FxHashMap::default(),
        }
    }

    pub(in crate::types::instantiation) fn are_reached_from_a_generic_impl(mut self) -> bool {
        let mut implemented = self.dispatched.generically_implemented_traits();
        implemented.any(|implemented| self.closes_in_trait(implemented))
    }

    fn closes_from(&mut self, binding: BindingId) -> bool {
        match self.visits.get(&binding) {
            Some(Visit::Entered) => return true,
            Some(Visit::Left) => return false,
            None => {}
        }
        self.visits.insert(binding, Visit::Entered);
        let closes = self.closes_through(binding);
        self.visits.insert(binding, Visit::Left);
        closes
    }

    fn closes_through(&mut self, binding: BindingId) -> bool {
        let definition = self.implementations.definition(binding);
        definition
            .filter(|definition| !definition.scheme.params.is_empty())
            .is_some_and(|definition| self.closes_within(&definition.value))
    }

    fn closes_within(&mut self, expr: &TypedExpr) -> bool {
        NeedTarget::named_by(expr).is_some_and(|target| self.closes_at(&target))
            || expr
                .children()
                .into_iter()
                .any(|child| self.closes_within(child))
    }

    fn closes_at(&mut self, target: &NeedTarget) -> bool {
        match target {
            NeedTarget::Definition(binding) => {
                match self.implementations.declared_method(*binding) {
                    Some(method) => self.closes_from_any(&method.bodies(self.program)),
                    None => self.closes_from(*binding),
                }
            }
            NeedTarget::Template(template) => TemplateBounds::of(template)
                .is_some_and(|bounds| bounds.traits().any(|bound| self.closes_in_trait(bound))),
            NeedTarget::Trait(binding) => self.closes_in_trait(*binding),
        }
    }

    fn closes_in_trait(&mut self, trait_binding: BindingId) -> bool {
        let methods = self.dispatched.by_trait(trait_binding);
        self.closes_from_any(&methods)
    }

    fn closes_from_any(&mut self, methods: &[BindingId]) -> bool {
        methods.iter().any(|method| self.closes_from(*method))
    }
}

#[cfg(test)]
mod tests {
    use super::DefinitionCycles;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::instantiation::Implementations;

    struct CyclesFixture;

    impl CyclesFixture {
        fn labeled_tag(label: &str) -> bool {
            Self::passed_by(&format!(
                "(use kernel trait)
                 (defstruct (tag a) :value a)
                 (trait labeled
                   (label (fn ((ref self)) int))
                   (shout (fn ((ref self)) int) (+ 1 (label self))))
                 (impl labeled int (label (n) 1))
                 (defn same (value) value)
                 (type count-down (fn (int) int))
                 (defn count-down (n) (if (= n 0) 0 (+ 1 (count-down (- n 1)))))
                 (impl labeled (tag a) (label (t) {label}))
                 (defn main () (println (label (->tag 1))))"
            ))
        }

        fn passed_by(source: &str) -> bool {
            let typed = TypedProgramFixture::new(source);
            let program = typed.program();
            DefinitionCycles::new(program, &Implementations::new(program))
                .are_reached_from_a_generic_impl()
        }
    }

    #[test]
    fn an_impl_that_calls_its_own_trait_method_closes_a_cycle() {
        assert!(CyclesFixture::labeled_tag("(label (:value t))"));
    }

    #[test]
    fn an_impl_that_calls_a_default_method_which_calls_it_closes_a_cycle() {
        assert!(CyclesFixture::labeled_tag("(shout (:value t))"));
    }

    #[test]
    fn a_function_called_twice_closes_no_cycle() {
        assert!(!CyclesFixture::labeled_tag("(+ (same 1) (same 2))"));
    }

    #[test]
    fn a_recursive_function_without_type_parameters_closes_no_cycle() {
        assert!(!CyclesFixture::labeled_tag("(count-down 3)"));
    }

    #[test]
    fn a_call_of_one_method_leaves_the_other_methods_of_its_trait_out() {
        assert!(!CyclesFixture::passed_by(
            "(use kernel trait)
             (defstruct (tag a) :value a)
             (trait labeled
               (label (fn ((ref self)) int))
               (shout (fn ((ref self)) int) (+ 1 (label self))))
             (impl labeled int (label (n) 1))
             (defstruct (box-of b) :inner b)
             (impl labeled (box-of b)
               (label (t) 2)
               (shout (t) (label t)))
             (trait opening (opening (fn ((ref self)) int)))
             (impl opening (tag a) (opening (t) (+ (label (:value t)) (shout (:value t)))))
             (defn main () (println (opening (->tag 1))))",
        ));
    }
}
