use super::closure::Closure;
use super::closure_hand_overs::ClosureHandOvers;
use super::taken_captures::TakenCaptures;

pub struct TakingClosure<'w> {
    pub closure: Closure<'w>,
    pub taken: TakenCaptures,
    pub owns_a_capture: bool,
    pub hand_overs: ClosureHandOvers,
}
