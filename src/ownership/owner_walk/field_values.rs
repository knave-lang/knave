use std::rc::Rc;

use super::call_scope::{CallScope, ScopedValue};
use super::declared_paths::DeclaredPaths;
use super::value_part::ValuePart;
use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::types::{Type, TypedExpr, TypedProgram};

pub(super) struct FieldValues<'p> {
    program: &'p TypedProgram,
    paths: DeclaredPaths<'p>,
}

impl<'p> FieldValues<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            paths: DeclaredPaths::new(program),
        }
    }

    pub(super) fn built(
        &self,
        structure: BindingId,
        written: &'p [(FieldLabel, TypedExpr)],
        scope: &Rc<CallScope<'p>>,
    ) -> Vec<ScopedValue<'p>> {
        (self.names(structure))
            .filter_map(|name| Self::written_as(name, written))
            .map(|value| ScopedValue::whole(value, scope))
            .collect()
    }

    pub(super) fn updated(
        &self,
        base: &ScopedValue<'p>,
        structure: BindingId,
        written: &'p [(FieldLabel, TypedExpr)],
    ) -> Vec<ScopedValue<'p>> {
        (self.names(structure).enumerate())
            .map(|(position, name)| match Self::written_as(name, written) {
                Some(value) => ScopedValue::whole(value, &base.scope),
                None => base.with_part(ValuePart::held_by(structure, position)),
            })
            .collect()
    }

    pub(super) fn part_read(&self, owner: &Type, label: &FieldLabel) -> Option<ValuePart> {
        let Type::Named(holder, _) = owner.referent().innermost_referent() else {
            return None;
        };
        if let FieldSpelling::Pair(_) = label.spelling {
            return self.paths.pair_part(*holder, label);
        }
        let position = self.position(*holder, label)?;
        Some(ValuePart::held_by(*holder, position))
    }

    pub(super) fn position(&self, structure: BindingId, label: &FieldLabel) -> Option<usize> {
        self.names(structure).position(|name| name == &*label.name)
    }

    fn names(&self, structure: BindingId) -> impl Iterator<Item = &'p str> + use<'p> {
        let structs = self.program.declarations.types().structs();
        (structs.get(structure).into_iter())
            .flat_map(|definition| &definition.fields)
            .map(|(name, _)| &**name)
    }

    fn written_as(name: &str, written: &'p [(FieldLabel, TypedExpr)]) -> Option<&'p TypedExpr> {
        (written.iter())
            .find(|(label, _)| *label.name == *name)
            .map(|(_, value)| value)
    }
}
