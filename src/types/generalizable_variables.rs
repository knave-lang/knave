use rustc_hash::FxHashMap;

use super::read_variables::ReadVariables;
use super::ty::{Type, TypeVar};
use super::typed::{TypedExpr, TypedExprKind};
use crate::core::{BindingId, TypeExpr};
use crate::source::Span;

pub(super) struct GeneralizableVariables<'c> {
    signatures: &'c FxHashMap<BindingId, (TypeExpr, Span)>,
    component: &'c FxHashMap<BindingId, Type>,
    reads: ReadVariables<'c>,
}

impl<'c> GeneralizableVariables<'c> {
    pub(super) fn new(
        signatures: &'c FxHashMap<BindingId, (TypeExpr, Span)>,
        component: &'c FxHashMap<BindingId, Type>,
        reads: ReadVariables<'c>,
    ) -> Self {
        Self {
            signatures,
            component,
            reads,
        }
    }

    pub(super) fn of(&self, members: &[(BindingId, &TypedExpr)]) -> Vec<TypeVar> {
        let mut vars = Vec::new();
        for (binding, value) in members {
            if self.generalizes(binding, value) {
                self.reads
                    .add_free_vars(&self.component[binding], &mut vars);
            }
        }
        vars
    }

    fn generalizes(&self, binding: &BindingId, value: &TypedExpr) -> bool {
        !self.signatures.contains_key(binding) && matches!(value.kind, TypedExprKind::Fn(_))
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::GeneralizableVariables;
    use crate::core::{BindingId, TypeExpr, TypeExprKind};
    use crate::source::Span;
    use crate::types::fields::FieldTraitBindings;
    use crate::types::generalization_fixture::GeneralizationFixture;
    use crate::types::read_variables::ReadVariables;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::unifier::Unifier;
    use crate::types::{Bound, Type, TypeVar};

    const HAS_NAME: BindingId = BindingId::from_index(10);

    struct GeneralizableVariablesFixture {
        unifier: Unifier,
        field_traits: FieldTraitBindings,
        signatures: FxHashMap<BindingId, (TypeExpr, Span)>,
        component: FxHashMap<BindingId, Type>,
    }

    impl GeneralizableVariablesFixture {
        fn new() -> Self {
            let mut field_traits = FieldTraitBindings::default();
            field_traits.record("name".into(), HAS_NAME);
            Self {
                unifier: Unifier::default(),
                field_traits,
                signatures: FxHashMap::default(),
                component: FxHashMap::default(),
            }
        }

        fn fresh_var(&mut self) -> TypeVar {
            let Type::Var(var) = self.unifier.fresh() else {
                unreachable!("a fresh type is a variable");
            };
            var
        }

        fn function_of(&mut self, binding: BindingId, vars: &[TypeVar]) -> TypedExpr {
            let parameters: Vec<Type> = vars.iter().map(|var| Type::Var(*var)).collect();
            let value = GeneralizationFixture::function(parameters, Type::unit());
            self.component.insert(binding, value.ty.clone());
            value
        }

        fn plain_value_of(&mut self, binding: BindingId, var: TypeVar) -> TypedExpr {
            self.component.insert(binding, Type::Var(var));
            TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Local(binding)),
                ty: Type::Var(var),
                span: GeneralizationFixture::span(),
            }
        }

        fn sign(&mut self, binding: BindingId) {
            let span = GeneralizationFixture::span();
            let signature = TypeExpr::new(TypeExprKind::Hole, span);
            self.signatures.insert(binding, (signature, span));
        }

        fn variables(&self) -> GeneralizableVariables<'_> {
            GeneralizableVariables::new(
                &self.signatures,
                &self.component,
                ReadVariables::new(&self.field_traits, &self.unifier),
            )
        }
    }

    #[test]
    fn collects_each_free_variable_of_unsigned_functions_once() {
        let mut fixture = GeneralizableVariablesFixture::new();
        let shared = fixture.fresh_var();
        let own = fixture.fresh_var();
        let first = fixture.function_of(BindingId::from_index(0), &[shared]);
        let second = fixture.function_of(BindingId::from_index(1), &[shared, own]);
        let members = [
            (BindingId::from_index(0), &first),
            (BindingId::from_index(1), &second),
        ];
        assert_eq!(fixture.variables().of(&members), vec![shared, own]);
    }

    #[test]
    fn skips_a_function_with_a_signature() {
        let mut fixture = GeneralizableVariablesFixture::new();
        let var = fixture.fresh_var();
        let signed = fixture.function_of(BindingId::from_index(0), &[var]);
        fixture.sign(BindingId::from_index(0));
        let members = [(BindingId::from_index(0), &signed)];
        assert!(fixture.variables().of(&members).is_empty());
    }

    #[test]
    fn skips_a_value_that_is_not_a_function() {
        let mut fixture = GeneralizableVariablesFixture::new();
        let var = fixture.fresh_var();
        let plain = fixture.plain_value_of(BindingId::from_index(0), var);
        let members = [(BindingId::from_index(0), &plain)];
        assert!(fixture.variables().of(&members).is_empty());
    }

    #[test]
    fn follows_a_field_read_to_its_variable() {
        let mut fixture = GeneralizableVariablesFixture::new();
        let owner = fixture.fresh_var();
        let read = fixture.fresh_var();
        (fixture.unifier).add_bound(owner, Bound::with_argument(HAS_NAME, Type::Var(read)));
        let function = fixture.function_of(BindingId::from_index(0), &[owner]);
        let members = [(BindingId::from_index(0), &function)];
        assert_eq!(fixture.variables().of(&members), vec![owner, read]);
    }
}
