use super::copy::CopyRules;
use super::escaping_borrow::EscapingBorrow;
use super::fields::{
    FieldChanges, FieldReader, FieldTraitNames, FieldTraitPlan, OverlappingLoans, ProgramDrops,
    UnorderedCalls,
};
use super::owner_uses::OwnerUses;
use super::ty::Type;
use super::typed::{TypedDefinition, TypedExpr, TypedProgram};
use super::written_refusal::{ChangeRefusal, ReadRefusal, UseRefusal, WrittenRefusal};
use crate::source::Span;

pub(super) struct ReaderShape<'p> {
    program: &'p TypedProgram,
    copy: CopyRules<'p>,
    drops: ProgramDrops<'p>,
}

impl<'p> ReaderShape<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
            drops: ProgramDrops::new(program),
        }
    }

    pub(super) fn program(&self) -> &'p TypedProgram {
        self.program
    }

    pub(super) fn refusal(
        &self,
        reader: &FieldReader,
        plan: &FieldTraitPlan,
    ) -> Option<WrittenRefusal> {
        if matches!(plan.read, Type::Function(..)) {
            Some(WrittenRefusal::Read(ReadRefusal::Function))
        } else if let Some(moved) = self.refused_move(reader, plan) {
            Some(WrittenRefusal::Use(UseRefusal::MovesOwner(moved)))
        } else if let Some(refusal) = self.change_refusal(reader) {
            Some(WrittenRefusal::Use(UseRefusal::Changes(refusal)))
        } else if self.escapes(reader, plan) {
            Some(WrittenRefusal::Use(UseRefusal::leaving(plan.kind)))
        } else {
            self.name_refusal(reader, plan).map(WrittenRefusal::Use)
        }
    }

    fn name_refusal(&self, reader: &FieldReader, plan: &FieldTraitPlan) -> Option<UseRefusal> {
        let names = FieldTraitNames::new(self.program);
        let copy_takes_getter = || self.copies_owner(plan) && names.copy_takes_getter(reader);
        if !names.are_free(reader) || copy_takes_getter() {
            Some(UseRefusal::NameTaken)
        } else if plan.changes.is_by(reader.owner) && !names.are_free_for_a_change(reader) {
            Some(UseRefusal::ChangingNameTaken)
        } else {
            None
        }
    }

    pub(super) fn copies_owner(&self, plan: &FieldTraitPlan) -> bool {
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
            OwnerUses::new(&self.program.template_borrows, &self.copy)
                .first_move(reader, self.definition(reader)?)
        }
    }

    pub(super) fn change_refusal(&self, reader: &FieldReader) -> Option<ChangeRefusal> {
        let value = &self.definition(reader)?.value;
        let changed =
            FieldChanges::new(reader, &self.program.ownership.parameter_modes).places(value);
        if changed.is_empty() {
            None
        } else if changed.into_iter().any(Self::is_part_of_a_shared_owner) {
            Some(ChangeRefusal::SharedOwner)
        } else if OverlappingLoans::new(self.program, reader).within(value) {
            Some(ChangeRefusal::LendsWhileChanging)
        } else if let Some(unordered) = self.unordered_calls(reader).first_in(value) {
            Some(unordered)
        } else if self.program.type_holds_borrow(reader.read.referent()) {
            Some(ChangeRefusal::BorrowingField)
        } else {
            None
        }
    }

    fn unordered_calls<'r>(&'r self, reader: &'r FieldReader) -> UnorderedCalls<'r> {
        UnorderedCalls::new(self.program, reader, &self.drops)
    }

    fn is_part_of_a_shared_owner(place: &TypedExpr) -> bool {
        (place.field_place()).is_some_and(|place| matches!(place.root_type, Type::Ref(..)))
    }

    fn definition(&self, reader: &FieldReader) -> Option<&'p TypedDefinition> {
        let mut definitions = (self.program.modules.iter()).flat_map(|module| &module.definitions);
        definitions.find(|definition| definition.binding == reader.binding)
    }
}
