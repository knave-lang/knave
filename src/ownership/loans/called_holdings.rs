use super::call_site::CallSite;
use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;

pub struct CalledHoldings<'c, 'w> {
    pub site: &'c CallSite<'w>,
    pub callee: Holdings,
    pub passed: Vec<PassedHoldings>,
}
