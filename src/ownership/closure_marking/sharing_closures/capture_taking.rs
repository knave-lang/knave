use rustc_hash::FxHashSet;

use crate::core::{BindingId, ReferenceKind};
use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::loans::{
    Borrowing, CaptureRecord, CaptureUse, CaptureUses, LoanPlace, PlaceAccess, TakenCaptures,
};
use crate::ownership::moved_captures::UnreportedMoves;
use crate::ownership::part_types::PartTypes;
use crate::types::{CopyRules, OpaqueTypes, Type, TypeDeclarations, TypedLambda, TypedProgram};

pub struct CaptureTaking<'a> {
    copy: CopyRules<'a>,
    parts: PartTypes<'a>,
    opaque: OpaqueTypes<'a>,
    types: &'a TypeDeclarations,
    destroyed: &'a FxHashSet<BindingId>,
}

impl<'a> CaptureTaking<'a> {
    pub fn new(program: &'a TypedProgram, destroyed: &'a FxHashSet<BindingId>) -> Self {
        Self {
            copy: CopyRules::new(&program.declarations, &program.generics),
            parts: PartTypes::new(program.declarations.types()),
            opaque: OpaqueTypes::new(program.declarations.types().rust_types()),
            types: program.declarations.types(),
            destroyed,
        }
    }

    pub fn of(&self, closure: &TypedLambda) -> TakenCaptures {
        let own = LocalDefinitions::default().of(closure);
        let mut record = CaptureRecord::default();
        (CaptureUses::in_body_of(closure).into_iter())
            .filter(|captured| !own.contains(&captured.place.root()))
            .for_each(|captured| self.add(captured, &mut record));
        record.finished()
    }

    fn add(&self, captured: CaptureUse<'_>, record: &mut CaptureRecord) {
        match self.moved_by(&captured) {
            Some(place) => record.add_moved(place),
            None => record.add_copy(Self::copy_of(&captured)),
        }
        if self.takes_without_a_report(&captured) {
            record.add_unreported(captured.place.clone());
        }
        if captured.kind == ReferenceKind::Mutable {
            record.add_change(captured.place);
        }
    }

    fn takes_without_a_report(&self, captured: &CaptureUse<'_>) -> bool {
        (captured.read.field_place()).is_some_and(|place| {
            self.opaque.occur_in(place.root_type)
                || (self.parts.along(&place).last()).is_some_and(|taken| self.unreported(taken))
        })
    }

    fn unreported(&self, taken: &Type) -> bool {
        UnreportedMoves::new(&self.copy, self.types).include(taken)
    }

    fn moved_by(&self, captured: &CaptureUse<'_>) -> Option<LoanPlace> {
        let holders = self.parts.along(&captured.read.field_place()?);
        let (taken, around) = holders.split_last()?;
        if self.copy.is_copy(taken) {
            return None;
        }
        let undivided = around.iter().position(|holder| self.is_undivided(holder));
        let taken_depth = undivided.unwrap_or(around.len());
        Some(captured.place.clone().holder_at(taken_depth))
    }

    fn copy_of(captured: &CaptureUse<'_>) -> PlaceAccess {
        PlaceAccess::new(captured.place.clone(), &Borrowing, captured.read.span)
    }

    fn is_undivided(&self, holder: &Type) -> bool {
        matches!(holder, Type::Named(name, _) if self.destroyed.contains(name))
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::closure_marking::sharing_fixture::SharingFixture;

    #[test]
    fn a_rust_type_read_after_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (number (new-cell 5) seen (delay (fn () (read number)))) (println (read-cell number)) seen)"
            ),
            [false]
        );
    }

    #[test]
    fn a_rust_type_that_nothing_reads_after_the_closure_leaves_it_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (number (new-cell 5) seen (delay (fn () (read number)))) seen)"
            ),
            [true]
        );
    }
}
