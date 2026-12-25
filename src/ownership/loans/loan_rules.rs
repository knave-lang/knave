use super::borrow_holding_types::BorrowHoldingTypes;
use super::loan_shapes::LoanShapes;
use super::loan_ties::LoanTies;
use super::reference_coercions::ReferenceCoercions;
use super::type_memo::TypeMemo;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::update_bases::UpdateBases;
use crate::types::{Type, TypedProgram};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: LoanTies<'p>,
    shapes: LoanShapes<'p>,
    coercions: ReferenceCoercions<'p>,
    copy: InstantiatedCopies<'p>,
    moved: TypeMemo,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> LoanRules<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: LoanTies::new(program),
            shapes: LoanShapes::new(program),
            coercions: ReferenceCoercions::new(program),
            copy: InstantiatedCopies::new(program),
            moved: TypeMemo::default(),
            borrow_holding: BorrowHoldingTypes::new(program),
        }
    }

    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn ties(&self) -> &LoanTies<'p> {
        &self.ties
    }

    pub fn shapes(&self) -> &LoanShapes<'p> {
        &self.shapes
    }

    pub fn coercions(&self) -> &ReferenceCoercions<'p> {
        &self.coercions
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        UpdateBases::new(
            self.program.declarations.types().structs(),
            self.copy.rules(),
        )
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}
