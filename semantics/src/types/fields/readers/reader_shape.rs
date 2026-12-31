use super::escaping_borrow::EscapingBorrow;
use super::field_changes::FieldChanges;
use super::owner_uses::OwnerUses;
use super::written_refusal::{ReadRefusal, UseRefusal, WrittenRefusal};
use crate::source::Span;
use crate::types::fields::{FieldReader, FieldTraitNames, FieldTraitPlan};
use crate::types::traits::CopyRules;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(in crate::types) struct ReaderShape<'p> {
    program: &'p TypedProgram,
    copy: CopyRules<'p>,
}

impl<'p> ReaderShape<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub(in crate::types) fn refusal(
        &self,
        reader: &FieldReader,
        plan: &FieldTraitPlan,
    ) -> Option<WrittenRefusal> {
        let names = FieldTraitNames::new(self.program);
        if matches!(plan.read, Type::Function(..)) {
            Some(WrittenRefusal::Read(ReadRefusal::Function))
        } else if self.changes_a_field(reader) {
            Some(WrittenRefusal::Use(UseRefusal::ChangesField))
        } else if let Some(moved) = self.refused_move(reader, plan) {
            Some(WrittenRefusal::Use(UseRefusal::MovesOwner(moved)))
        } else if self.escapes(reader, plan) {
            Some(WrittenRefusal::Use(UseRefusal::leaving(plan.kind)))
        } else if !names.are_free(reader)
            || (self.copies_owner(plan) && names.copy_takes_getter(reader))
        {
            Some(WrittenRefusal::Use(UseRefusal::NameTaken))
        } else {
            None
        }
    }

    pub(in crate::types) fn copies_owner(&self, plan: &FieldTraitPlan) -> bool {
        (plan.implementors.iter()).all(|implementor| self.copy.is_copy(implementor))
    }

    fn escapes(&self, reader: &FieldReader, plan: &FieldTraitPlan) -> bool {
        let escaping = EscapingBorrow::new(self.program);
        if self.copies_owner(plan) {
            escaping.escapes_copied_owner(reader, plan)
        } else {
            escaping.escapes(reader, plan)
        }
    }

    fn refused_move(&self, reader: &FieldReader, plan: &FieldTraitPlan) -> Option<Span> {
        let may_move = reader.inferred_at.is_inferred() || self.copies_owner(plan);
        if may_move {
            None
        } else {
            OwnerUses::new(&self.program.templates.borrows, &self.copy)
                .first_move(reader, self.definition(reader)?)
        }
    }

    pub(in crate::types) fn changes_a_field(&self, reader: &FieldReader) -> bool {
        let definition = self.definition(reader);
        definition.is_some_and(|definition| FieldChanges::new(reader).within(&definition.value))
    }

    fn definition(&self, reader: &FieldReader) -> Option<&'p TypedDefinition> {
        let mut definitions = (self.program.modules.iter()).flat_map(|module| &module.definitions);
        definitions.find(|definition| definition.binding == reader.binding)
    }
}
