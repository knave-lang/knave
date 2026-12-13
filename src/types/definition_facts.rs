use super::collected_facts::CollectedFacts;
use super::graph::Definition;
use super::reached_traits::{ReachedDeclaration, ReachedTraits};
use crate::core::{
    BindingId, BodyItem, CoreModule, Expr, ExprKind, Leaf, StructExpr, TypeExpr, TypeExprKind,
};

pub(super) struct DefinitionFacts<'a> {
    collected: &'a mut CollectedFacts,
}

impl<'a> DefinitionFacts<'a> {
    pub(super) fn new(collected: &'a mut CollectedFacts) -> Self {
        Self { collected }
    }

    pub(super) fn record_definition_facts(&mut self, definitions: &[Definition]) {
        for definition in definitions {
            self.record_single_field_reader(definition.binding, definition.value);
            self.record_written_parameters(definition.binding, definition.value);
            (self.collected.literals).record_parameters(definition.binding, definition.value);
        }
    }

    fn record_single_field_reader(&mut self, binding: BindingId, value: &Expr) {
        let ExprKind::Fn(lambda) = value.kind() else {
            return;
        };
        let [parameter] = lambda.params.as_slice() else {
            return;
        };
        let [BodyItem::Expr(body)] = lambda.body.items.as_slice() else {
            return;
        };
        let ExprKind::Struct(StructExpr::Field(owner, label)) = body.kind() else {
            return;
        };
        let ExprKind::Leaf(Leaf::Var(owner_binding)) = owner.kind() else {
            return;
        };
        if *owner_binding == parameter.binding {
            self.collected
                .single_field_readers
                .insert(binding, label.name.clone());
        }
    }

    fn record_written_parameters(&mut self, binding: BindingId, value: &Expr) {
        let ExprKind::Fn(lambda) = value.kind() else {
            return;
        };
        let signature = self
            .collected
            .signatures
            .get(&binding)
            .map(|(signature, _)| signature);
        let written = lambda
            .params
            .iter()
            .enumerate()
            .map(|(position, param)| {
                param.annotation.is_some()
                    || signature.is_some_and(|signature| {
                        Self::signature_parameter_is_written(signature, position)
                    })
            })
            .collect();
        self.collected
            .checking_facts
            .written_parameters
            .insert(binding, written);
    }

    fn signature_parameter_is_written(signature: &TypeExpr, position: usize) -> bool {
        match signature.kind() {
            TypeExprKind::Function(_, parameters, _) => parameters
                .get(position)
                .is_none_or(|parameter| !matches!(parameter.kind(), TypeExprKind::Hole)),
            _ => true,
        }
    }

    pub(super) fn record_trait_arguments(
        &mut self,
        modules: &[CoreModule],
        reached: &ReachedTraits,
    ) {
        for ReachedDeclaration { declaration, .. } in reached.declarations(modules) {
            if (declaration.implementors.get().iter())
                .any(|entry| Self::entry_uses_with(&entry.implementor))
            {
                self.collected
                    .checking_facts
                    .trait_arguments
                    .insert(declaration.binding);
            }
        }
    }

    fn entry_uses_with(entry: &TypeExpr) -> bool {
        match entry.kind() {
            TypeExprKind::With(..) => true,
            TypeExprKind::Where(_, inner) => Self::entry_uses_with(inner),
            _ => false,
        }
    }

    pub(super) fn record_type_arities(&mut self, modules: &[CoreModule]) {
        for item in modules.iter().flat_map(|module| &module.items) {
            if let Some((binding, params)) = item.kind.declared_type() {
                let arity = params.iter().filter(|binder| !binder.lifetime).count();
                self.collected.type_arities.insert(binding, arity);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DefinitionFacts;
    use crate::core::{BindingId, ItemKind};
    use crate::types::TypedSource;
    use crate::types::collected_facts::CollectedFacts;
    use crate::types::graph::DefinitionGraph;

    struct RecordedFixture {
        source: TypedSource,
        collected: CollectedFacts,
    }

    impl RecordedFixture {
        fn record(text: &str) -> Self {
            let source = TypedSource::expand(text);
            let mut collected = CollectedFacts::default();
            Self::collect_signatures(&source, &mut collected);
            let graph = DefinitionGraph::of(source.program());
            let modules = &source.program().modules;
            let mut facts = DefinitionFacts::new(&mut collected);
            facts.record_type_arities(modules);
            facts.record_trait_arguments(modules, graph.reach().traits());
            facts.record_definition_facts(graph.definitions());
            Self { source, collected }
        }

        fn collect_signatures(source: &TypedSource, collected: &mut CollectedFacts) {
            for item in source
                .program()
                .modules
                .iter()
                .flat_map(|module| &module.items)
            {
                if let ItemKind::Signature(binding, signature) = &item.kind {
                    (collected.signatures).insert(*binding, (signature.clone(), item.span));
                }
            }
        }

        fn written_parameters(&self, name: &str) -> &[bool] {
            let binding = self.entry_definition(name);
            &self.collected.checking_facts.written_parameters[&binding]
        }

        fn is_single_field_reader(&self, name: &str) -> bool {
            let binding = self.entry_definition(name);
            self.collected.single_field_readers.contains_key(&binding)
        }

        fn arity(&self, name: &str) -> Option<usize> {
            let binding = self.binding_named(name);
            self.collected.type_arities.get(&binding).copied()
        }

        fn takes_argument(&self, name: &str) -> bool {
            let binding = self.binding_named(name);
            self.collected.checking_facts.takes_argument(binding)
        }

        fn binding_named(&self, name: &str) -> BindingId {
            let bindings = &self.source.program().bindings;
            (bindings.ids())
                .find(|binding| bindings.get(*binding).name() == name)
                .expect("the program binds the name")
        }

        fn entry_definition(&self, name: &str) -> BindingId {
            let program = self.source.program();
            let entry = (program.modules.iter())
                .find(|module| module.id == program.entry.module)
                .expect("the program has its entry module");
            (entry.items.iter())
                .find_map(|item| match &item.kind {
                    ItemKind::Def(binding, _) if program.bindings.get(*binding).name() == name => {
                        Some(*binding)
                    }
                    _ => None,
                })
                .expect("the entry module defines the name")
        }
    }

    #[test]
    fn a_parameter_past_the_end_of_its_signature_is_written() {
        let fixture = RecordedFixture::record(
            "(type pick (fn (i64) i64))\n(defn pick (kept dropped) kept)\n",
        );
        assert_eq!(fixture.written_parameters("pick"), [true, true]);
    }

    #[test]
    fn a_hole_in_the_signature_leaves_its_parameter_unwritten() {
        let fixture = RecordedFixture::record(
            "(type scale (fn (f64 _) _))\n(defn scale (factor amount) amount)\n",
        );
        assert_eq!(fixture.written_parameters("scale"), [true, false]);
    }

    #[test]
    fn a_function_of_one_parameter_that_returns_its_field_is_a_single_field_reader() {
        let fixture = RecordedFixture::record(
            "(defstruct badge\n  :size u16)\n\n(defn badge-size (shown) (:size shown))\n",
        );
        assert!(fixture.is_single_field_reader("badge-size"));
    }

    #[test]
    fn a_function_of_two_parameters_that_returns_a_field_is_no_single_field_reader() {
        let fixture = RecordedFixture::record(
            "(defstruct badge\n  :size u16)\n\n(defn first-size (shown other) (:size shown))\n",
        );
        assert!(!fixture.is_single_field_reader("first-size"));
    }

    #[test]
    fn a_function_that_returns_a_field_of_a_field_is_no_single_field_reader() {
        let fixture = RecordedFixture::record(
            "(defstruct badge\n  :size u16)\n\n(defstruct garage\n  :badge badge)\n\n(defn badge-size-of (shown) (:size (:badge shown)))\n",
        );
        assert!(!fixture.is_single_field_reader("badge-size-of"));
    }

    #[test]
    fn a_function_that_does_more_before_its_field_is_no_single_field_reader() {
        let fixture = RecordedFixture::record(
            "(defstruct badge\n  :size u16)\n\n(defn noisy-size (shown)\n  (println \"size\")\n  (:size shown))\n",
        );
        assert!(!fixture.is_single_field_reader("noisy-size"));
    }

    #[test]
    fn a_declared_type_takes_one_argument_per_type_parameter() {
        let fixture = RecordedFixture::record(
            "(defstruct (pairing left right)\n  :left left\n  :right right)\n",
        );
        assert_eq!(fixture.arity("pairing"), Some(2));
    }

    #[test]
    fn a_lifetime_parameter_takes_no_type_argument() {
        let fixture =
            RecordedFixture::record("(defstruct (view 'life item)\n  :item (ref 'life item))\n");
        assert_eq!(fixture.arity("view"), Some(1));
    }

    #[test]
    fn a_trait_with_an_implementor_written_with_with_takes_an_argument() {
        let fixture = RecordedFixture::record(
            "(rust-trait comparable \"PartialEq\"\n  i64\n  (with i64 i64))\n\n(def same?\n  (rust \"{&0} == {&1}\"\n    (where ((a (comparable b)) b)\n      (fn (a b) bool))))\n",
        );
        assert!(fixture.takes_argument("comparable"));
    }

    #[test]
    fn a_trait_with_a_where_implementor_written_with_with_takes_an_argument() {
        let fixture = RecordedFixture::record(
            "(rust-trait comparable \"PartialEq\"\n  i64\n  (where ((a (comparable b)) b)\n    (with (ref a) (ref b))))\n\n(def same?\n  (rust \"{&0} == {&1}\"\n    (where ((a (comparable b)) b)\n      (fn (a b) bool))))\n",
        );
        assert!(fixture.takes_argument("comparable"));
    }

    #[test]
    fn a_trait_with_no_implementor_written_with_with_takes_no_argument() {
        let fixture = RecordedFixture::record(
            "(rust-trait shown \"Display\"\n  i64\n  (where ((a shown)) (ref a)))\n\n(def show\n  (rust \"{0}\"\n    (where ((a shown))\n      (fn (a) string))))\n",
        );
        assert!(!fixture.takes_argument("shown"));
    }
}
