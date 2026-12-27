use super::borrow_holding_types::BorrowHoldingTypes;
use super::kept_reads::KeptReads;
use super::type_memo::TypeMemo;
use super::value_detail::ValueDetail;
use crate::ownership::call_ties::CallTies;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::update_bases::UpdateBases;
use crate::types::Type;

pub struct LoanRules<'p> {
    ties: Box<dyn CallTies + 'p>,
    kept: KeptReads<'p>,
    values: Box<dyn ValueDetail + 'p>,
    copy: InstantiatedCopies<'p>,
    moved: TypeMemo,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> LoanRules<'p> {
    pub fn new(
        values: impl ValueDetail + 'p,
        ties: impl CallTies + 'p,
        kept: KeptReads<'p>,
    ) -> Self {
        let program = kept.program();
        Self {
            ties: Box::new(ties),
            kept,
            values: Box::new(values),
            copy: InstantiatedCopies::new(program),
            moved: TypeMemo::default(),
            borrow_holding: BorrowHoldingTypes::new(program),
        }
    }

    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn ties(&self) -> &(dyn CallTies + 'p) {
        self.ties.as_ref()
    }

    pub fn kept_reads(&self) -> &KeptReads<'p> {
        &self.kept
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        let program = self.values.fields().parts().program();
        UpdateBases::new(program.declarations.types().structs(), self.copy.rules())
    }

    pub fn values(&self) -> &(dyn ValueDetail + 'p) {
        self.values.as_ref()
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}
