use std::rc::Rc;

use super::field_owner_problems::FieldOwnerProblems;
use crate::core::{BindingArena, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::declarations::Declarations;
use crate::types::display::NameDisplay;
use crate::types::problems::{BoundedOwnerProblems, TypeProblems};
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedExpr;
use crate::types::unifier::Unifier;

pub(in crate::types) struct FieldBounds<'c> {
    unifier: &'c Unifier,
    declarations: &'c Declarations,
    bindings: &'c BindingArena,
}

impl<'c> FieldBounds<'c> {
    pub(in crate::types) fn new(
        unifier: &'c Unifier,
        declarations: &'c Declarations,
        bindings: &'c BindingArena,
    ) -> Self {
        Self {
            unifier,
            declarations,
            bindings,
        }
    }

    pub(in crate::types) fn read(&self, owner: &Type, field: &str) -> Option<Type> {
        let field_traits = self.declarations.traits().rust_paths().field_traits();
        let binding = field_traits.bindings().trait_of(field)?;
        let generic = self.generic_owner(owner)?;
        let bounds = self.unifier.generic_bounds(generic).iter();
        bounds
            .filter(|bound| bound.binding == binding)
            .find_map(|bound| bound.argument.clone())
    }

    pub(in crate::types) fn unbound_read(
        &self,
        shown: &str,
        value: &TypedExpr,
        label: &FieldLabel,
    ) -> Diagnostic {
        match self.bound_fields(&value.ty) {
            Some(fields) => {
                self.unbound_field(BoundedOwnerProblems::new(shown, &fields), label, value.span)
            }
            None => TypeProblems::no_fields(shown, value.span),
        }
    }

    fn unbound_field(
        &self,
        problems: BoundedOwnerProblems,
        label: &FieldLabel,
        span: Span,
    ) -> Diagnostic {
        let structs = &self.declarations.types().structs;
        match structs.with_field(&label.name).as_slice() {
            [] => FieldOwnerProblems::undeclared(label, structs.closest_field(&label.name)),
            [sole] => {
                let declarer = NameDisplay::new(self.bindings).show(*sole);
                problems.sole_declarer_read(label, &declarer, span)
            }
            _ => problems.unbound_read(label, span),
        }
    }

    pub(in crate::types) fn unbound_update(
        &self,
        shown: &str,
        owner: &Type,
        span: Span,
    ) -> Diagnostic {
        match self.bound_fields(owner) {
            Some(fields) => BoundedOwnerProblems::new(shown, &fields).update(span),
            None => TypeProblems::no_fields(shown, span),
        }
    }

    fn bound_fields(&self, owner: &Type) -> Option<Vec<Rc<str>>> {
        let field_traits = self.declarations.traits().rust_paths().field_traits();
        let generic = self.generic_owner(owner)?;
        let fields: Vec<Rc<str>> = (self.unifier.generic_bounds(generic).iter())
            .filter_map(|bound| field_traits.bindings().field_of(bound.binding).cloned())
            .collect();
        (!fields.is_empty()).then_some(fields)
    }

    fn generic_owner(&self, owner: &Type) -> Option<GenericId> {
        match self.unifier.shallow(owner) {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.generic_owner(&inner),
            Type::Generic(generic) => Some(generic),
            _ => None,
        }
    }
}
