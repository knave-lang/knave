use super::stored_holdings::StoredHoldings;
use super::temporary_drop::TemporaryDrop;

#[derive(Default)]
pub struct OutlivedLoans {
    pub drops: Vec<TemporaryDrop>,
    pub stored: Vec<StoredHoldings>,
}
