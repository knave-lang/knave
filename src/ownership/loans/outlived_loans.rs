use super::overwrite::Overwrite;
use super::scope_end::ScopeEnd;
use super::stored_holdings::StoredHoldings;

#[derive(Default)]
pub struct OutlivedLoans {
    pub ends: Vec<ScopeEnd>,
    pub stored: Vec<StoredHoldings>,
    pub overwritten: Vec<Overwrite>,
}
