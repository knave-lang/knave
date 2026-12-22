use super::collected_facts::CollectedFacts;
use super::function_aliases::{AliasedFunction, FunctionAliases};
use super::graph::Definition;
use crate::core::{BindingId, BodyItem, Expr, ExprKind, Leaf, StructExpr, TypeExpr, TypeExprKind};

pub(super) struct DefinitionFacts<'a> {
    collected: &'a mut CollectedFacts,
}

impl<'a> DefinitionFacts<'a> {
    pub(super) fn new(collected: &'a mut CollectedFacts) -> Self {
        Self { collected }
    }

    pub(super) fn record(&mut self, definitions: &[Definition]) {
        for definition in definitions {
            self.record_single_field_reader(definition.binding, definition.value);
            self.record_written_parameters(definition.binding, definition.value);
            (self.collected.literals).record_parameters(definition.binding, definition.value);
        }
        for aliased in FunctionAliases::among(definitions.iter()).aliased() {
            self.record_alias_parameters(&aliased);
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
        let written = (lambda.params.iter().enumerate())
            .map(|(position, param)| {
                param.annotation.is_some() || self.signature_writes(binding, position)
            })
            .collect();
        (self.collected.checking_facts.written_parameters).record(binding, written);
    }

    fn record_alias_parameters(&mut self, aliased: &AliasedFunction) {
        if let Some(lambda) = aliased.lambda {
            (self.collected.checking_facts.alias_parameters).record(aliased.alias, lambda);
        }
        if let Some(count) = self.alias_parameter_count(aliased) {
            let written = (0..count)
                .map(|position| self.signature_writes(aliased.alias, position))
                .collect();
            (self.collected.checking_facts.written_parameters).record(aliased.alias, written);
        }
    }

    fn alias_parameter_count(&self, aliased: &AliasedFunction) -> Option<usize> {
        match aliased.lambda {
            Some(lambda) => Some(lambda.params.len()),
            None => self.signature_parameter_count(aliased.alias),
        }
    }

    fn signature_parameter_count(&self, binding: BindingId) -> Option<usize> {
        let Some((signature, _)) = self.collected.signatures.get(&binding) else {
            return Some(0);
        };
        match signature.kind() {
            TypeExprKind::Function(_, parameters, _) => Some(parameters.len()),
            _ => None,
        }
    }

    fn signature_writes(&self, binding: BindingId, position: usize) -> bool {
        (self.collected.signatures.get(&binding))
            .is_some_and(|(signature, _)| Self::signature_parameter_is_written(signature, position))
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

        fn is_written(&self, name: &str, position: usize) -> bool {
            let written = &self.collected.checking_facts.written_parameters;
            written.written_at(self.entry_definition(name), position)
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
    fn an_alias_leaves_the_written_parameters_of_its_function_unwritten() {
        let fixture = RecordedFixture::record(
            "(def alias scale)\n(defn scale ((factor f64) amount) (* factor amount))\n",
        );
        assert_eq!(fixture.written_parameters("alias"), [false, false]);
    }

    #[test]
    fn an_alias_of_an_alias_leaves_its_parameters_unwritten() {
        let fixture = RecordedFixture::record(
            "(type middle (fn (f64) f64))\n(def alias middle)\n(def middle scale)\n(defn scale ((factor f64)) factor)\n",
        );
        assert_eq!(fixture.written_parameters("middle"), [true]);
        assert_eq!(fixture.written_parameters("alias"), [false]);
    }

    #[test]
    fn an_alias_of_a_template_leaves_its_parameters_unwritten() {
        let fixture = RecordedFixture::record("(def add! push!)\n");
        assert!(!fixture.is_written("add!", 0));
    }

    #[test]
    fn a_signature_writes_the_parameters_of_an_alias_of_a_template() {
        let fixture = RecordedFixture::record(
            "(type add! (fn ((mut (vec i64)) _) unit))\n(def add! push!)\n",
        );
        assert_eq!(fixture.written_parameters("add!"), [true, false]);
    }

    #[test]
    fn a_signature_that_names_its_type_writes_every_parameter_of_an_alias_of_a_template() {
        let fixture = RecordedFixture::record("(type add! i64)\n(def add! push!)\n");
        assert!(fixture.is_written("add!", 0));
    }

    #[test]
    fn an_alias_takes_the_written_parameters_of_its_own_signature() {
        let fixture = RecordedFixture::record(
            "(type alias (fn (_ f64) _))\n(def alias scale)\n(defn scale (factor amount) (* factor amount))\n",
        );
        assert_eq!(fixture.written_parameters("alias"), [false, true]);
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
