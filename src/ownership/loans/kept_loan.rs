use super::lent_temporary_value::LentTemporaryValue;
use super::loan_holder::LoanHolder;

pub struct KeptLoan {
    pub temporary: LentTemporaryValue,
    pub holder: LoanHolder,
}
