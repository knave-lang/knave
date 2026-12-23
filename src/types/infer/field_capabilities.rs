use std::rc::Rc;

use crate::core::{BindingId, FieldLabel};
use crate::source::Span;
use crate::types::checker::TypeChecker;
use crate::types::fields::{FieldBounds, FieldRead, OpenFieldReads};
use crate::types::forms::{DeclaredFieldReads, FieldReadSources, MacroFieldReads};
use crate::types::ty::Type;

impl FieldReadSources for TypeChecker {
    fn field_bounds(&self) -> FieldBounds<'_> {
        TypeChecker::field_bounds(self)
    }

    fn open_field_reads(&mut self) -> OpenFieldReads<'_> {
        TypeChecker::open_field_reads(self)
    }
}

impl DeclaredFieldReads for TypeChecker {
    fn declared_read(
        &self,
        owner: BindingId,
        label: &FieldLabel,
        arguments: &[Type],
    ) -> Option<FieldRead> {
        let reads = self.open_read();
        let definition = self.declarations.types().structs.get(owner)?;
        if self.collected.copies.calls.reads_openly(label.span) {
            reads.through_bound(definition, &label.name, arguments)
        } else {
            reads.instantiated(definition, &label.name, arguments)
        }
    }

    fn closest_field_of(&self, owner: BindingId, field: &str) -> Option<Rc<str>> {
        (self.declarations.types().structs.get(owner))
            .and_then(|definition| definition.closest_field(field))
    }

    fn closest_declared_field(&self, field: &str) -> Option<Rc<str>> {
        self.declarations.types().structs.closest_field(field)
    }
}

impl MacroFieldReads for TypeChecker {
    fn record_macro_field_read(&mut self, label: &FieldLabel, span: Span) {
        TypeChecker::record_macro_field_read(self, label, span);
    }
}
