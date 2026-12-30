use super::body_facts::BodyFacts;
use super::finished_body::FinishedBody;
use super::holders::WhileLive;
use super::lost_lenders::LostLenders;

pub struct BodyWalks<'w> {
    divided: FinishedBody<'w>,
    whole: FinishedBody<'w>,
    lenders: LostLenders,
}

impl<'w> BodyWalks<'w> {
    pub fn new(divided: FinishedBody<'w>, whole: FinishedBody<'w>, lenders: LostLenders) -> Self {
        Self {
            divided,
            whole,
            lenders,
        }
    }

    pub fn restored(self) -> BodyFacts<'w> {
        let lost = self.whole.lost_loans(&self.lenders, &self.divided);
        self.divided.restoring(&lost).facts(&WhileLive)
    }
}
