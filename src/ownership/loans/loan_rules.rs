use super::borrow_holding_types::BorrowHoldingTypes;
use super::loan_shapes::LoanShapes;
use super::method_ties::MethodTies;
use super::type_memo::TypeMemo;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::result_ties::ResultTies;
use crate::ownership::update_bases::UpdateBases;
use crate::types::{TemplateTies, Type, TypedExpr, TypedProgram};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: ResultTies<'p>,
    methods: MethodTies<'p>,
    shapes: LoanShapes<'p>,
    copy: InstantiatedCopies<'p>,
    moved: TypeMemo,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> LoanRules<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: ResultTies::new(program),
            methods: MethodTies::new(program),
            shapes: LoanShapes::new(program),
            copy: InstantiatedCopies::new(program),
            moved: TypeMemo::default(),
            borrow_holding: BorrowHoldingTypes::new(program),
        }
    }

    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn hold_a_borrow_behind(&self, references: usize, ty: &Type) -> bool {
        let copied = (0..references).fold(ty, |ty, _| ty.referent());
        self.borrow_holding.include(copied)
    }

    pub fn ties_of(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        self.ties.of(callee).or_else(|| self.methods.of(callee))
    }

    pub fn result_ties(&self) -> &ResultTies<'p> {
        &self.ties
    }

    pub fn shapes(&self) -> &LoanShapes<'p> {
        &self.shapes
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
