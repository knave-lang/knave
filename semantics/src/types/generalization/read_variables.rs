use super::mentioned_generics::MentionedGenerics;
use crate::types::fields::FieldTraitBindings;
use crate::types::generic_registry::GenericRegistry;
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::type_variables::TypeVariables;
use crate::types::unifier::Unifier;

pub(in crate::types) struct ReadVariables<'r> {
    bindings: &'r FieldTraitBindings,
    unifier: &'r Unifier,
    generics: &'r GenericRegistry,
}

impl<'r> ReadVariables<'r> {
    pub(in crate::types) fn new(
        bindings: &'r FieldTraitBindings,
        unifier: &'r Unifier,
        generics: &'r GenericRegistry,
    ) -> Self {
        Self {
            bindings,
            unifier,
            generics,
        }
    }

    pub(in crate::types) fn add_free_vars(&self, value: &Type, vars: &mut Vec<TypeVar>) {
        let variables = TypeVariables::new(self.unifier);
        for var in variables.free_in(value) {
            if !vars.contains(&var) {
                vars.push(var);
            }
        }
        self.add_read_vars(vars, variables);
    }

    fn add_read_vars(&self, vars: &mut Vec<TypeVar>, variables: TypeVariables<'_>) {
        if self.bindings.is_empty() {
            return;
        }
        let mut position = 0;
        while let Some(var) = vars.get(position).copied() {
            let bounds = self.unifier.substitution().bounds(var);
            for found in self.reads(bounds).flat_map(|read| variables.free_in(read)) {
                if !vars.contains(&found) {
                    vars.push(found);
                }
            }
            position += 1;
        }
    }

    pub(in crate::types) fn add_generics(&self, mentioned: &mut MentionedGenerics) {
        if self.bindings.is_empty() {
            return;
        }
        let mut position = 0;
        while let Some(param) = mentioned
            .get(position)
            .and_then(|id| self.generics.param(id))
        {
            for read in self.reads(&param.bounds) {
                mentioned.collect(&self.unifier.substitution().resolve(read));
            }
            position += 1;
        }
    }

    fn reads<'b>(&'b self, bounds: &'b [Bound]) -> impl Iterator<Item = &'b Type> {
        (bounds.iter())
            .filter(|bound| self.bindings.is_field_bound(bound))
            .filter_map(|bound| bound.argument.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use crate::core::BindingId;
    use crate::types::generalization::mentioned_generics::MentionedGenerics;
    use crate::types::generalization::read_variables_fixture::ReadVariablesFixture;
    use crate::types::{Bound, Type};

    const DISPLAY: BindingId = BindingId::from_index(1);

    #[test]
    fn follows_the_read_of_a_field_bound_to_its_variables() {
        let mut fixture = ReadVariablesFixture::new();
        let owner = fixture.fresh_var();
        let read = fixture.fresh_var();
        let unrelated = fixture.fresh_var();
        let name_read = Bound::with_argument(ReadVariablesFixture::HAS_NAME, Type::Var(read));
        fixture.add_bound(owner, name_read);
        fixture.add_bound(owner, Bound::with_argument(DISPLAY, Type::Var(unrelated)));
        let mut vars = Vec::new();
        fixture
            .read_variables()
            .add_free_vars(&Type::Var(owner), &mut vars);
        assert_eq!(vars, vec![owner, read]);
    }

    #[test]
    fn follows_the_read_of_a_field_bound_to_its_generics() {
        let mut fixture = ReadVariablesFixture::new();
        let read = fixture.declare("B", Vec::new());
        let name_read =
            Bound::with_argument(ReadVariablesFixture::HAS_NAME, Type::Generic(read.id));
        let owner = fixture.declare("A", vec![name_read]);
        let mut mentioned = MentionedGenerics::of(&Type::Generic(owner.id));
        fixture.read_variables().add_generics(&mut mentioned);
        assert_eq!(mentioned.into_ids(), vec![owner.id, read.id]);
    }
}
