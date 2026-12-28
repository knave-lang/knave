use std::borrow::Cow;

use super::function_place::FunctionPlace;
use super::lifetime_scope::LifetimeScope;
use super::result_borrow::ResultBorrow;
use super::type_position::TypePosition;
use crate::types::{Lifetime, TypedProgram};

pub(in crate::emit) struct TypePlace<'s> {
    position: TypePosition,
    scope: Cow<'s, LifetimeScope>,
}

impl<'s> TypePlace<'s> {
    pub(in crate::emit) fn new(position: TypePosition, scope: &'s LifetimeScope) -> Self {
        Self {
            position,
            scope: Cow::Borrowed(scope),
        }
    }

    pub(in crate::emit) fn inner(&self) -> TypePlace<'_> {
        TypePlace::new(self.position.inner(), &self.scope)
    }

    pub(in crate::emit) fn behind_reference(&self) -> TypePlace<'_> {
        let Some(outer) = &self.scope.outer_reference else {
            return self.inner();
        };
        let mut scope = self.scope.clone().into_owned();
        scope.outer_reference = outer.entered();
        TypePlace {
            position: self.position.inner(),
            scope: Cow::Owned(scope),
        }
    }

    pub(in crate::emit) fn inside_opaque_type(
        &self,
        hides_borrow: impl FnOnce() -> bool,
    ) -> Option<TypePlace<'_>> {
        let hidden = match self.position {
            TypePosition::Value => return None,
            TypePosition::Signature if hides_borrow() => {
                self.naming_elided(|scope| scope.hidden.issue_for_opaque_type())
            }
            TypePosition::Signature | TypePosition::StaticResult => Cow::Borrowed(&*self.scope),
        };
        Some(TypePlace {
            position: self.position.inner(),
            scope: hidden,
        })
    }

    pub(in crate::emit) fn function(&self, borrow: ResultBorrow) -> FunctionPlace {
        let scope = match (self.position, borrow) {
            (TypePosition::Signature, ResultBorrow::Nothing)
            | (TypePosition::StaticResult | TypePosition::Value, _) => Cow::Borrowed(&*self.scope),
            (TypePosition::Signature, _) => {
                self.naming_elided(|scope| scope.hidden.issue_for_function_type())
            }
        };
        FunctionPlace::new(self.position, borrow, &scope)
    }

    pub(in crate::emit) fn reference_lifetime(
        &self,
        lifetime: Lifetime,
        program: &TypedProgram,
    ) -> String {
        match &self.scope.outer_reference {
            Some(outer) if lifetime == Lifetime::Elided => outer.show(),
            _ => self
                .lifetime_name(lifetime, program)
                .map_or_else(String::new, |name| format!("{name} ")),
        }
    }

    pub(in crate::emit) fn lifetime_name(
        &self,
        lifetime: Lifetime,
        program: &TypedProgram,
    ) -> Option<String> {
        match lifetime {
            Lifetime::Elided => self.position.elided_name(&self.scope),
            Lifetime::Written(binding) => self.scope.names.name_of(binding, program),
        }
    }

    fn naming_elided(
        &self,
        issue: impl FnOnce(&LifetimeScope) -> Option<String>,
    ) -> Cow<'_, LifetimeScope> {
        if self.scope.elided.is_some() {
            return Cow::Borrowed(&self.scope);
        }
        issue(&self.scope).map_or(Cow::Borrowed(&*self.scope), |name| {
            let mut scope = self.scope.clone().into_owned();
            scope.elided = Some(name);
            Cow::Owned(scope)
        })
    }
}
