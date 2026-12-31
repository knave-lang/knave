use super::defaulted_result::DefaultedResult;
use super::variable_table::VariableTable;
use crate::types::literal_kind::LiteralKind;
use crate::types::ty::{Bound, Type, TypeVar};

#[derive(Clone, Copy)]
pub(in crate::types) struct Substitution<'v> {
    variables: &'v VariableTable,
}

impl<'v> Substitution<'v> {
    pub(super) fn new(variables: &'v VariableTable) -> Self {
        Self { variables }
    }

    pub(in crate::types) fn resolve(self, value: &Type) -> Type {
        match self.shallow(value) {
            Type::Named(binding, arguments) => Type::Named(binding, self.resolve_all(&arguments)),
            Type::Function(kind, parameters, result) => Type::Function(
                kind,
                self.resolve_all(&parameters),
                Box::new(self.resolve(&result)),
            ),
            Type::Ref(lifetime, inner) => Type::Ref(lifetime, Box::new(self.resolve(&inner))),
            Type::Mut(lifetime, inner) => Type::Mut(lifetime, Box::new(self.resolve(&inner))),
            other => other,
        }
    }

    pub(in crate::types) fn resolve_bound(self, bound: &Bound) -> Bound {
        Bound {
            binding: bound.binding,
            argument: bound
                .argument
                .as_ref()
                .map(|argument| self.resolve(argument)),
            origins: bound.origins.clone(),
        }
    }

    pub(in crate::types) fn shallow(self, value: &Type) -> Type {
        let Type::Var(start) = value else {
            return value.clone();
        };
        let last = self.last_var(*start);
        self.shorten_chain(*start, last);
        match self.variables.state(last).link.binding() {
            Some(bound) => bound.clone(),
            None => Type::Var(last),
        }
    }

    pub(in crate::types) fn bounds(self, var: TypeVar) -> &'v [Bound] {
        self.variables.state(self.last_var(var)).bounds.as_slice()
    }

    pub(in crate::types) fn literal_kind(self, var: TypeVar) -> Option<LiteralKind> {
        self.variables.state(var).literal.kind()
    }

    pub(in crate::types) fn defaulted_result(self, var: TypeVar) -> Option<DefaultedResult> {
        self.variables.state(var).literal.defaulted_result()
    }

    fn resolve_all(self, values: &[Type]) -> Vec<Type> {
        values.iter().map(|value| self.resolve(value)).collect()
    }

    fn last_var(self, start: TypeVar) -> TypeVar {
        let mut current = start;
        while let Some(next) = self.next_var(current) {
            current = next;
        }
        current
    }

    fn shorten_chain(self, start: TypeVar, last: TypeVar) {
        let mut current = start;
        while current != last
            && let Some(next) = self.next_var(current)
        {
            self.variables.state(current).link.shorten_to(last);
            current = next;
        }
    }

    fn next_var(self, var: TypeVar) -> Option<TypeVar> {
        self.variables.state(var).link.next()
    }
}
