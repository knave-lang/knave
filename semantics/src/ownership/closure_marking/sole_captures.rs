use super::met_types::MetTypes;
use super::written_body::WrittenBody;
use crate::core::BindingId;
use crate::ownership::captured_reads::{CapturedRead, CapturedReads};
use crate::ownership::part_types::PartTypes;
use crate::types::owners::PlainDrop;
use crate::types::{CloneRules, Type, TypedLambda, TypedProgram};

pub struct SoleCaptures<'l> {
    closure: &'l TypedLambda,
    reads: Vec<CapturedRead<'l>>,
}

impl<'l> SoleCaptures<'l> {
    pub fn of(closure: &'l TypedLambda, function: &WrittenBody) -> Option<Self> {
        let reads = CapturedReads::of(closure);
        let inside = WrittenBody::of(closure);
        let is_only_use = (reads.iter().map(|captured| captured.place.root)).all(|local| {
            function.binds_beside(local, closure)
                && function.mentions(local) == inside.mentions(local)
        });
        (is_only_use && !reads.is_empty()).then_some(Self { closure, reads })
    }

    pub fn locals(&self) -> Vec<BindingId> {
        self.reads
            .iter()
            .map(|captured| captured.place.root)
            .collect()
    }

    pub fn end_as_plain_values(&self, plain: &PlainDrop) -> bool {
        (self.reads.iter()).all(|captured| plain.is_plain(captured.place.root_type))
    }

    pub fn are_clone_where_owned(&self, program: &TypedProgram) -> bool {
        let clone = CloneRules::new(&program.declarations, &program.generics);
        (self.reads.iter())
            .filter(|captured| !Self::reaches(captured, program, Type::is_reference))
            .all(|captured| clone.is_clone(&captured.read.ty))
    }

    pub fn include_an_owned_place(&self, program: &TypedProgram) -> bool {
        (self.reads.iter()).any(|captured| !Self::reaches(captured, program, Type::is_reference))
    }

    pub fn include_a_mut_borrow(&self, program: &TypedProgram) -> bool {
        (self.reads.iter())
            .any(|captured| Self::reaches(captured, program, |step| matches!(step, Type::Mut(..))))
    }

    pub fn met_types(&self) -> MetTypes<'l> {
        let captured = (self.reads.iter()).map(|captured| captured.place.root_type);
        MetTypes::new(self.closure, captured.collect())
    }

    fn reaches(
        captured: &CapturedRead,
        program: &TypedProgram,
        sought: impl Fn(&Type) -> bool,
    ) -> bool {
        let parts = PartTypes::new(program.declarations.types());
        let mut step = Some(captured.place.root_type.clone());
        let mut labels = captured.place.path.iter();
        while let Some(ty) = step {
            if sought(&ty) {
                return true;
            }
            step = labels.next().and_then(|label| parts.at(&ty, label));
        }
        false
    }
}
