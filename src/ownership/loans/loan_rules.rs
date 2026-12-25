use super::borrow_holding_types::BorrowHoldingTypes;
use super::declared_parts::DeclaredParts;
use super::lent_temporaries::LentTemporaries;
use super::stored_references::StoredReferences;
use super::type_memo::TypeMemo;
use crate::ownership::call_ties::CallTies;
use crate::ownership::copied_parameters::CopiedParameters;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::one_lifetime_structs::OneLifetimeStructs;
use crate::ownership::update_bases::UpdateBases;
use crate::types::owners::OwnerLifting;
use crate::types::{SureArms, Type, TypedProgram};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: Box<dyn CallTies + 'p>,
    kept: Box<dyn KeptBorrows + 'p>,
    one_lifetime: OneLifetimeStructs<'p>,
    copy: InstantiatedCopies<'p>,
    moved: TypeMemo,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> LoanRules<'p> {
    pub fn new(
        program: &'p TypedProgram,
        ties: impl CallTies + 'p,
        kept: impl KeptBorrows + 'p,
    ) -> Self {
        Self {
            program,
            ties: Box::new(ties),
            kept: Box::new(kept),
            one_lifetime: OneLifetimeStructs::new(program),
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

    pub fn kept_borrows(&self) -> &(dyn KeptBorrows + 'p) {
        self.kept.as_ref()
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        UpdateBases::new(
            self.program.declarations.types().structs(),
            self.copy.rules(),
        )
    }

    pub fn stored_references(&self) -> StoredReferences<'_> {
        StoredReferences::new(self.program, self.kept.as_ref(), &self.one_lifetime)
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}

impl<'r> From<&'r LoanRules<'_>> for DeclaredParts<'r> {
    fn from(rules: &'r LoanRules<'_>) -> Self {
        Self::new(rules.program, rules.kept.as_ref())
    }
}

impl<'r, 'p> From<&'r LoanRules<'p>> for CopiedParameters<'r, 'p> {
    fn from(rules: &'r LoanRules<'p>) -> Self {
        Self::new(rules.program, rules.copy.rules())
    }
}

impl<'p> From<&LoanRules<'p>> for OwnerLifting<'p> {
    fn from(rules: &LoanRules<'p>) -> Self {
        Self::new(rules.program)
    }
}

impl<'p> From<&LoanRules<'p>> for SureArms<'p> {
    fn from(rules: &LoanRules<'p>) -> Self {
        Self::from(rules.program)
    }
}

impl<'r> From<&'r LoanRules<'_>> for LentTemporaries<'r> {
    fn from(rules: &'r LoanRules<'_>) -> Self {
        Self::new(
            rules.program,
            rules.stored_references(),
            rules.borrow_holding_types(),
        )
    }
}
