use super::shared_layers::SharedLayers;
use super::type_memo::TypeMemo;
use crate::types::{BorrowingTypes, ClosureHolders, Type, TypedProgram};

pub struct BorrowHoldingTypes<'p> {
    program: &'p TypedProgram,
    closure_holders: ClosureHolders,
    layers: SharedLayers<'p>,
    keeping_a_borrow: TypeMemo,
}

impl<'p> BorrowHoldingTypes<'p> {
    pub fn new(program: &'p TypedProgram, closure_holders: ClosureHolders) -> Self {
        Self {
            program,
            closure_holders,
            layers: SharedLayers::new(program),
            keeping_a_borrow: TypeMemo::default(),
        }
    }

    pub fn include(&self, ty: &Type) -> bool {
        self.can_keep_a_closure(ty)
            || self
                .keeping_a_borrow
                .answer(ty, |ty| self.keeps_a_borrow(ty))
    }

    fn keeps_a_borrow(&self, ty: &Type) -> bool {
        BorrowingTypes::of(self.program).keeps_borrow(ty) || self.layers.exist_in(ty)
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        self.closure_holders.include(ty, rust_types)
    }
}
