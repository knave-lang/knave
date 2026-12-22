use rustc_hash::FxHashMap;

use super::read_variables::ReadVariables;
use crate::core::{BindingId, TypeExpr};
use crate::source::Span;
use crate::types::component_types::ComponentTypes;
use crate::types::ty::TypeVar;
use crate::types::typed::{TypedExpr, TypedExprKind};

pub(in crate::types) struct GeneralizableVariables<'c> {
    signatures: &'c FxHashMap<BindingId, (TypeExpr, Span)>,
    component: &'c ComponentTypes,
    reads: ReadVariables<'c>,
}

impl<'c> GeneralizableVariables<'c> {
    pub(in crate::types) fn new(
        signatures: &'c FxHashMap<BindingId, (TypeExpr, Span)>,
        component: &'c ComponentTypes,
        reads: ReadVariables<'c>,
    ) -> Self {
        Self {
            signatures,
            component,
            reads,
        }
    }

    pub(in crate::types) fn of(&self, members: &[(BindingId, &TypedExpr)]) -> Vec<TypeVar> {
        let mut vars = Vec::new();
        for (binding, value) in members {
            if self.generalizes(binding, value) {
                self.reads
                    .add_free_vars(self.component.expected(*binding), &mut vars);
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
    use crate::types::component_types::ComponentTypes;
    use crate::types::generalization::generalization_fixture::GeneralizationFixture;
    use crate::types::generalization::read_variables_fixture::ReadVariablesFixture;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::{Bound, Type, TypeVar};

    const FIRST: BindingId = BindingId::from_index(1);
    const SECOND: BindingId = BindingId::from_index(2);

    struct GeneralizableVariablesFixture {
        reads: ReadVariablesFixture,
        signatures: FxHashMap<BindingId, (TypeExpr, Span)>,
        component: ComponentTypes,
    }

    impl GeneralizableVariablesFixture {
        fn new() -> Self {
            Self {
                reads: ReadVariablesFixture::new(),
                signatures: FxHashMap::default(),
                component: ComponentTypes::default(),
            }
        }

        fn function_of(&mut self, binding: BindingId, vars: &[TypeVar]) -> TypedExpr {
            let parameters: Vec<Type> = vars.iter().map(|var| Type::Var(*var)).collect();
            let value = GeneralizationFixture::function(parameters, Type::unit());
            self.component.expect(binding, value.ty.clone());
            value
        }

        fn plain_value_of(&mut self, binding: BindingId, var: TypeVar) -> TypedExpr {
            self.component.expect(binding, Type::Var(var));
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
                self.reads.read_variables(),
            )
        }
    }

    #[test]
    fn collects_each_free_variable_of_unsigned_functions_once() {
        let mut fixture = GeneralizableVariablesFixture::new();
        let shared = fixture.reads.fresh_var();
        let own = fixture.reads.fresh_var();
        let first = fixture.function_of(FIRST, &[shared]);
        let second = fixture.function_of(SECOND, &[shared, own]);
        let members = [(FIRST, &first), (SECOND, &second)];
        assert_eq!(fixture.variables().of(&members), vec![shared, own]);
    }

    #[test]
    fn skips_a_function_with_a_signature() {
        let mut fixture = GeneralizableVariablesFixture::new();
        let var = fixture.reads.fresh_var();
        let signed = fixture.function_of(FIRST, &[var]);
        fixture.sign(FIRST);
        let members = [(FIRST, &signed)];
        assert!(fixture.variables().of(&members).is_empty());
    }

    #[test]
    fn skips_a_value_that_is_not_a_function() {
        let mut fixture = GeneralizableVariablesFixture::new();
        let var = fixture.reads.fresh_var();
        let plain = fixture.plain_value_of(FIRST, var);
        let members = [(FIRST, &plain)];
        assert!(fixture.variables().of(&members).is_empty());
    }

    #[test]
    fn follows_a_field_read_to_its_variable() {
        let mut fixture = GeneralizableVariablesFixture::new();
        let owner = fixture.reads.fresh_var();
        let read = fixture.reads.fresh_var();
        let name_read = Bound::with_argument(ReadVariablesFixture::HAS_NAME, Type::Var(read));
        fixture.reads.add_bound(owner, name_read);
        let function = fixture.function_of(FIRST, &[owner]);
        let members = [(FIRST, &function)];
        assert_eq!(fixture.variables().of(&members), vec![owner, read]);
    }
}
