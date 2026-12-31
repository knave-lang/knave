use std::rc::Rc;

use super::declaring_structs::DeclaringStructs;
use super::field_owner_problems::FieldOwnerProblems;
use super::field_visibility::FieldVisibility;
use super::shared_fields::SharedFields;
use crate::core::FieldLabel;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::display::NameDisplay;
use crate::types::passing::PassingTables;
use crate::types::problems::{BoundedOwnerProblems, TypeProblems};
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedExpr;
use crate::types::unifier::Unifier;

pub(in crate::types) struct FieldBounds<'c> {
    unifier: &'c Unifier,
    tables: PassingTables<'c>,
}

impl<'c> FieldBounds<'c> {
    pub(in crate::types) fn new(unifier: &'c Unifier, tables: PassingTables<'c>) -> Self {
        Self { unifier, tables }
    }

    pub(in crate::types) fn read(&self, owner: &Type, field: &str) -> Option<Type> {
        let field_traits = self
            .tables
            .declarations
            .traits()
            .rust_paths()
            .field_traits();
        let binding = field_traits.bindings().trait_of(field)?;
        let generic = self.generic_owner(owner)?;
        let bounds = self.tables.declared_bounds().of(generic).iter();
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
        if (SharedFields::new(self.tables.declarations).trait_for(label)).is_some() {
            return problems.unbound_read(label, span);
        }
        let declaring = DeclaringStructs::of(self.tables.declarations.types(), &[label]).seen();
        match declaring.as_slice() {
            [sole] => {
                let declarer = NameDisplay::new(self.tables.bindings).show(*sole);
                problems.sole_declarer_read(label, &declarer, span)
            }
            _ => {
                let visibility =
                    FieldVisibility::new(self.tables.declarations, self.tables.bindings);
                FieldOwnerProblems::undeclared(label, visibility.closest_field(label))
            }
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
        let field_traits = self
            .tables
            .declarations
            .traits()
            .rust_paths()
            .field_traits();
        let generic = self.generic_owner(owner)?;
        let fields: Vec<Rc<str>> = (self.tables.declared_bounds().of(generic).iter())
            .filter_map(|bound| field_traits.bindings().field_of(bound.binding).cloned())
            .collect();
        (!fields.is_empty()).then_some(fields)
    }

    fn generic_owner(&self, owner: &Type) -> Option<GenericId> {
        match self.unifier.substitution().shallow(owner) {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.generic_owner(&inner),
            Type::Generic(generic) => Some(generic),
            _ => None,
        }
    }
}
