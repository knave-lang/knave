use super::closure::Closure;
use super::taken_captures::TakenCaptures;

pub struct TakingClosure<'w> {
    pub closure: Closure<'w>,
    pub taken: TakenCaptures,
}
