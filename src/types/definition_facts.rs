use super::assumed_collections::AssumedCollections;
use super::collected_facts::CollectedFacts;
use super::graph::Definition;
use super::reached_traits::{ReachedDeclaration, ReachedTraits};
use crate::core::{
    BindingId, BodyItem, CoreModule, Expr, ExprKind, Leaf, StructExpr, TypeExpr, TypeExprKind,
};

pub(super) struct DefinitionFacts<'a> {
    collected: &'a mut CollectedFacts,
    assumed_collections: &'a mut AssumedCollections,
}

impl<'a> DefinitionFacts<'a> {
    pub(super) fn new(
        collected: &'a mut CollectedFacts,
        assumed_collections: &'a mut AssumedCollections,
    ) -> Self {
        Self {
            collected,
            assumed_collections,
        }
    }

    pub(super) fn record_definition_facts(&mut self, definitions: &[Definition]) {
        for definition in definitions {
            self.record_single_field_reader(definition.binding, definition.value);
            self.record_written_parameters(definition.binding, definition.value);
            self.assumed_collections
                .record_parameters(definition.binding, definition.value);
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
