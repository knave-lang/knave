use super::obligation::Obligation;
use super::waiting_obligation::{OpenVariable, WaitingObligation};

#[derive(Default)]
pub struct ObligationQueue {
    obligations: Vec<Obligation>,
    of_checked_components: Vec<WaitingObligation>,
    another_pass_can_progress: bool,
}

impl ObligationQueue {
    pub fn defer(&mut self, obligation: Obligation) {
        self.another_pass_can_progress = true;
        self.obligations.push(obligation);
    }

    pub fn leave_undecided(&mut self, obligation: Obligation) {
        self.obligations.push(obligation);
    }

    pub fn expect_progress_on_undecided(&mut self) {
        self.another_pass_can_progress |=
            !self.obligations.is_empty() || !self.of_checked_components.is_empty();
    }

    pub fn another_pass_can_progress(&self) -> bool {
        self.another_pass_can_progress
    }

    pub fn take_waiting(&mut self, is_due: impl Fn(&WaitingObligation) -> bool) -> Vec<Obligation> {
        (self.of_checked_components)
            .extract_if(.., |waiting| is_due(waiting))
            .map(|waiting| waiting.obligation)
            .collect()
    }

    pub fn set_undecided_aside(
        &mut self,
        open_variables: impl Fn(&Obligation) -> Vec<OpenVariable>,
    ) {
        let undecided = self.take().into_iter();
        let waiting = undecided.map(|obligation| WaitingObligation {
            open: open_variables(&obligation),
            obligation,
        });
        self.of_checked_components.extend(waiting);
    }

    pub fn replace(&mut self, queue: Self) -> Self {
        std::mem::replace(self, queue)
    }

    pub fn take(&mut self) -> Vec<Obligation> {
        self.another_pass_can_progress = false;
        std::mem::take(&mut self.obligations)
    }
}

#[cfg(test)]
mod tests {
    use super::ObligationQueue;
    use crate::core::BindingId;
    use crate::types::macros::MacroCallSites;
    use crate::types::obligations::waiting_obligation::OpenVariable;
    use crate::types::obligations::{Obligation, ObligationSite};
    use crate::types::ty::{Bound, Type, TypeVar};

    struct QueueFixture {
        queue: ObligationQueue,
    }

    impl QueueFixture {
        const DISPLAY: BindingId = BindingId::from_index(0);
        const CLONE: BindingId = BindingId::from_index(1);

        fn new() -> Self {
            Self {
                queue: ObligationQueue::default(),
            }
        }

        fn with_a_waiting_obligation_of_each_trait() -> Self {
            let mut fixture = Self::new();
            for required in [Self::DISPLAY, Self::CLONE] {
                (fixture.queue).leave_undecided(Self::obligation_of(required));
            }
            fixture.queue.set_undecided_aside(Self::open_variables);
            fixture
        }

        fn open_variables(obligation: &Obligation) -> Vec<OpenVariable> {
            vec![OpenVariable {
                var: Self::variable_of(obligation.bound.binding),
                literal: None,
            }]
        }

        fn variable_of(required: BindingId) -> TypeVar {
            TypeVar::new(required.index() as usize)
        }

        fn take_waiting_on(&mut self, required: BindingId) -> Vec<BindingId> {
            let var = Self::variable_of(required);
            let taken = (self.queue).take_waiting(|waiting| waiting.open[0].var == var);
            Self::required(&taken)
        }

        fn required(obligations: &[Obligation]) -> Vec<BindingId> {
            (obligations.iter())
                .map(|obligation| obligation.bound.binding)
                .collect()
        }

        fn obligation() -> Obligation {
            Self::obligation_of(Self::DISPLAY)
        }

        fn obligation_of(required: BindingId) -> Obligation {
            Obligation {
                bound: Bound::plain(required),
                implementor: Type::unit(),
                site: ObligationSite {
                    span: MacroCallSites::span(0),
                },
            }
        }
    }

    #[test]
    fn a_pass_can_progress_on_a_deferred_obligation_until_it_is_taken() {
        let mut fixture = QueueFixture::new();
        fixture.queue.defer(QueueFixture::obligation());
        assert!(fixture.queue.another_pass_can_progress());
        assert_eq!(fixture.queue.take().len(), 1);
        assert!(!fixture.queue.another_pass_can_progress());
    }

    #[test]
    fn a_selection_takes_the_waiting_obligations_it_matches_and_leaves_the_rest() {
        let mut fixture = QueueFixture::with_a_waiting_obligation_of_each_trait();
        let on_display = [QueueFixture::DISPLAY];
        assert_eq!(fixture.take_waiting_on(QueueFixture::DISPLAY), on_display);
        assert!(fixture.take_waiting_on(QueueFixture::DISPLAY).is_empty());
        let on_clone = [QueueFixture::CLONE];
        assert_eq!(fixture.take_waiting_on(QueueFixture::CLONE), on_clone);
    }

    #[test]
    fn an_obligation_set_aside_is_no_longer_undecided() {
        let mut fixture = QueueFixture::new();
        fixture.queue.defer(QueueFixture::obligation());
        fixture
            .queue
            .set_undecided_aside(QueueFixture::open_variables);
        assert!(!fixture.queue.another_pass_can_progress());
        assert!(fixture.queue.take().is_empty());
        let waiting = fixture.take_waiting_on(QueueFixture::DISPLAY);
        assert_eq!(waiting, [QueueFixture::DISPLAY]);
    }

    #[test]
    fn a_pass_can_progress_on_an_undecided_obligation_once_progress_is_expected() {
        let mut fixture = QueueFixture::new();
        fixture.queue.leave_undecided(QueueFixture::obligation());
        assert!(!fixture.queue.another_pass_can_progress());
        fixture.queue.expect_progress_on_undecided();
        assert!(fixture.queue.another_pass_can_progress());
    }

    #[test]
    fn no_pass_can_progress_without_an_undecided_obligation() {
        let mut fixture = QueueFixture::new();
        fixture.queue.expect_progress_on_undecided();
        assert!(!fixture.queue.another_pass_can_progress());
    }
}
