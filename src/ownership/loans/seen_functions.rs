use super::call_holdings::CallHoldings;
use super::closure::Closure;

#[derive(Default)]
pub struct SeenFunctions<'w> {
    pub closures: Vec<Closure<'w>>,
    pub calls: Vec<CallHoldings>,
}
