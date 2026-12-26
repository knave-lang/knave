use super::call_site::CallSite;
use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;

pub struct CalledHoldings<'c, 'w> {
    pub site: &'c CallSite<'w>,
    pub callee: Holdings,
    pub passed: Vec<PassedHoldings>,
    pub at: PointId,
}
