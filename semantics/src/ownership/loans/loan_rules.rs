use super::kept_reads::KeptReads;
use super::locals::OwnedTypes;
use super::value_detail::ValueDetail;
use super::walks::LoanTypes;
use crate::ownership::call_ties::CallTies;
use crate::ownership::update_bases::UpdateBases;

pub struct LoanRules<'p> {
    ties: Box<dyn CallTies + 'p>,
    kept: KeptReads<'p>,
    values: Box<dyn ValueDetail + 'p>,
    owned: OwnedTypes<'p>,
    types: LoanTypes<'p>,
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
            owned: OwnedTypes::new(program),
            types: LoanTypes::new(program),
        }
    }

    pub fn owned_types(&self) -> &OwnedTypes<'p> {
        &self.owned
    }

    pub fn ties(&self) -> &(dyn CallTies + 'p) {
        self.ties.as_ref()
    }

    pub fn kept_reads(&self) -> &KeptReads<'p> {
        &self.kept
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        let program = self.values.fields().parts().program();
        UpdateBases::new(
            program.declarations.types().structs(),
            self.owned.copy_rules(),
        )
    }

    pub fn values(&self) -> &(dyn ValueDetail + 'p) {
        self.values.as_ref()
    }

    pub fn types(&self) -> &LoanTypes<'p> {
        &self.types
    }
}
