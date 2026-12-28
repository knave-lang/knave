use super::collected_facts::CollectedFacts;
use super::graph::Definition;
use super::written_parameters::WrittenExtent;
use crate::core::{
    BindingId, BodyItem, Expr, ExprKind, Lambda, Leaf, StructExpr, TraitMethod, TypeExpr,
    TypeExprKind,
};

pub(super) struct DefinitionFacts<'a> {
    collected: &'a mut CollectedFacts,
}

impl<'a> DefinitionFacts<'a> {
    pub(super) fn new(collected: &'a mut CollectedFacts) -> Self {
        Self { collected }
    }

    pub(super) fn record<'d>(&mut self, definitions: impl IntoIterator<Item = &'d Definition<'d>>) {
        for definition in definitions {
            self.record_single_field_reader(definition.binding, definition.value);
            self.record_written_parameters(definition.binding, definition.value);
            (self.collected.literals.assumed_collections_mut())
                .record_parameters(definition.binding, definition.value);
        }
    }

    pub(super) fn record_methods(&mut self, methods: &[TraitMethod]) {
        let written_parameters = &mut self.collected.checking_facts.written_parameters;
        for method in methods {
            let written = WrittenExtent::of_text(&method.signature);
            written_parameters.record_value(method.binding, written);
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
        let signature = self.collected.signatures.get(&binding);
        let signature = signature.map(|(signature, _)| signature);
        let written_parameters = &mut self.collected.checking_facts.written_parameters;
        match value.kind() {
            ExprKind::Fn(lambda) => {
                written_parameters.record(binding, Self::lambda_parameters(lambda, signature));
            }
            ExprKind::Leaf(Leaf::Rust(template)) => {
                let written = WrittenExtent::of_text(&template.type_expr);
                written_parameters.record_value(binding, written);
            }
            _ => {
                let written = signature.map_or(WrittenExtent::Nowhere, WrittenExtent::of_text);
                written_parameters.record_value(binding, written);
            }
        }
    }

    fn lambda_parameters(
        lambda: &Lambda,
        signature: Option<&TypeExpr>,
    ) -> Vec<Option<WrittenExtent>> {
        let signed = signature.map_or(WrittenExtent::Nowhere, WrittenExtent::of_text);
        let parameters = lambda.params.iter().enumerate();
        parameters
            .map(|(position, param)| {
                if let Some(annotation) = &param.annotation {
                    return Some(WrittenExtent::of_text(annotation));
                }
                signature
                    .filter(|signature| Self::signature_parameter_is_written(signature, position))
                    .map(|_| signed)
            })
            .collect()
    }

    fn signature_parameter_is_written(signature: &TypeExpr, position: usize) -> bool {
        match signature.kind() {
            TypeExprKind::Function(_, parameters, _) => parameters
                .get(position)
                .is_none_or(|parameter| !matches!(parameter.kind(), TypeExprKind::Hole)),
            _ => true,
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
            DefinitionFacts::new(&mut collected).record(graph.definitions());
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

        fn written_parameters(&self, name: &str) -> Vec<bool> {
            let binding = self.entry_definition(name);
            let written = &self.collected.checking_facts.written_parameters;
            (0..written.written_parameter_count(binding))
                .map(|position| written.written_at(binding, position))
                .collect()
        }

        fn is_single_field_reader(&self, name: &str) -> bool {
            let binding = self.entry_definition(name);
            self.collected.single_field_readers.contains_key(&binding)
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
}
