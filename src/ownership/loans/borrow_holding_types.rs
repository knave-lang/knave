use super::shared_layers::SharedLayers;
use super::type_memo::TypeMemo;
use crate::ownership::ties::LendingTypes;
use crate::types::owners::PlainDrop;
use crate::types::{BorrowingTypes, Pipelines, Type, TypedProgram};

pub struct BorrowHoldingTypes<'p> {
    program: &'p TypedProgram,
    pipelines: Pipelines<'p>,
    layers: SharedLayers<'p>,
    keeping_a_borrow: TypeMemo,
    plain_drop: TypeMemo,
}

impl<'p> BorrowHoldingTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            layers: SharedLayers::new(program),
            keeping_a_borrow: TypeMemo::default(),
            plain_drop: TypeMemo::default(),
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

    pub fn are_read_by_the_drop_of(&self, ty: &Type) -> bool {
        self.include(ty) && !self.can_keep_a_closure(ty) && !self.drop_is_plain(ty)
    }

    fn drop_is_plain(&self, ty: &Type) -> bool {
        self.plain_drop
            .answer(ty, |ty| PlainDrop::new(self.program).is_plain(ty))
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
    }
}

impl LendingTypes for BorrowHoldingTypes<'_> {
    fn include(&self, ty: &Type) -> bool {
        Self::include(self, ty)
    }

    fn include_behind(&self, referent: &Type) -> bool {
        self.can_keep_a_closure(referent) || self.layers.exist_behind(referent)
    }

    fn include_apart_from_variables(&self, parameter: &Type) -> bool {
        self.pipelines.is_pipeline(parameter)
            || matches!(parameter, Type::Named(name, _) if self.program.definition_holds_borrow(*name))
    }
}
