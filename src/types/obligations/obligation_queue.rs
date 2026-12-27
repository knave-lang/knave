use super::obligation::Obligation;
use super::waiting_obligation::WaitingObligation;

#[derive(Default)]
pub struct ObligationQueue {
    obligations: Vec<Obligation>,
    of_checked_components: Vec<WaitingObligation>,
    holds_untried: bool,
}

impl ObligationQueue {
    pub fn defer(&mut self, obligation: Obligation) {
        self.holds_untried = true;
        self.obligations.push(obligation);
    }

    pub fn leave_undecided(&mut self, obligation: Obligation) {
        self.obligations.push(obligation);
    }

    pub fn retry_undecided(&mut self) {
        self.holds_untried |=
            !self.obligations.is_empty() || !self.of_checked_components.is_empty();
    }

    pub fn holds_untried(&self) -> bool {
        self.holds_untried
    }

    pub fn of_checked_components(&mut self) -> &mut Vec<WaitingObligation> {
        &mut self.of_checked_components
    }

    pub fn replace(&mut self, queue: Self) -> Self {
        std::mem::replace(self, queue)
    }

    pub fn take(&mut self) -> Vec<Obligation> {
        self.holds_untried = false;
        std::mem::take(&mut self.obligations)
    }
}

#[cfg(test)]
mod tests {
    use super::ObligationQueue;
    use crate::core::BindingId;
    use crate::types::macros::MacroCallSites;
    use crate::types::obligations::{Obligation, ObligationSite};
    use crate::types::ty::{Bound, Type};

    struct QueueFixture {
        queue: ObligationQueue,
    }

    impl QueueFixture {
        const DISPLAY: BindingId = BindingId::from_index(0);

        fn new() -> Self {
            Self {
                queue: ObligationQueue::default(),
            }
        }

        fn obligation() -> Obligation {
            Obligation {
                bound: Bound::plain(Self::DISPLAY),
                implementor: Type::unit(),
                site: ObligationSite {
                    span: MacroCallSites::span(0),
                },
            }
        }
    }

    #[test]
    fn a_deferred_obligation_is_untried_until_it_is_taken() {
        let mut fixture = QueueFixture::new();
        fixture.queue.defer(QueueFixture::obligation());
        assert!(fixture.queue.holds_untried());
        assert_eq!(fixture.queue.take().len(), 1);
        assert!(!fixture.queue.holds_untried());
    }

    #[test]
    fn an_undecided_obligation_is_untried_once_it_can_be_retried() {
        let mut fixture = QueueFixture::new();
        fixture.queue.leave_undecided(QueueFixture::obligation());
        assert!(!fixture.queue.holds_untried());
        fixture.queue.retry_undecided();
        assert!(fixture.queue.holds_untried());
    }

    #[test]
    fn a_retry_without_an_undecided_obligation_leaves_nothing_untried() {
        let mut fixture = QueueFixture::new();
        fixture.queue.retry_undecided();
        assert!(!fixture.queue.holds_untried());
    }
}
