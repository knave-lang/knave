use rustc_hash::FxHashMap;

use super::holdings::Holdings;
use super::lost_slots::LostSlots;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use crate::core::BindingId;
use crate::types::TypedExpr;

#[derive(Default)]
pub struct Losses<'w> {
    pub defined: FxHashMap<BindingId, LostSlots>,
    pub stored_into: Vec<Holdings>,
    pub received: Vec<Received<'w>>,
    pub unfollowed: Vec<Holdings>,
    pub given_to_closures: Vec<GivenToClosures>,
}

impl<'w> Losses<'w> {
    pub fn receive(
        &mut self,
        (callee, point): (&'w TypedExpr, PointId),
        passed: &[PassedHoldings],
    ) {
        if passed.iter().any(PassedHoldings::hold_a_lost_borrow) {
            self.received.push(Received {
                callee,
                point,
                held: Holdings::from(passed),
            });
        }
    }
}

pub struct Received<'w> {
    pub callee: &'w TypedExpr,
    pub point: PointId,
    pub held: Holdings,
}

pub struct GivenToClosures {
    pub closures: Holdings,
    pub given: Holdings,
}

#[cfg(test)]
mod tests {
    use super::{Holdings, Losses, PassedHoldings, PointId};
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::lost_slots::LostSlots;

    struct CallFixture {
        source: LambdaSource,
    }

    impl CallFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new("(defn main ()\n  (local callee 1)\n  (println callee))"),
            }
        }

        fn receipts_of(&self, held: Holdings) -> usize {
            let mut losses = Losses::default();
            let passed = [PassedHoldings::new(held, Holdings::default())];
            losses.receive((self.source.bound("callee"), PointId::ENTRY), &passed);
            losses.received.len()
        }
    }

    #[test]
    fn only_a_call_that_passes_a_lost_borrow_receives_one() {
        let call = CallFixture::new();
        assert_eq!(call.receipts_of(LostSlots::everywhere().into()), 1);
        assert_eq!(call.receipts_of(Holdings::default()), 0);
    }
}
