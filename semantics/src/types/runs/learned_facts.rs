use super::site_facts::SiteFacts;
use crate::types::pinning::KnownUnreached;

#[derive(Clone, Default)]
pub struct LearnedFacts {
    sites: SiteFacts,
    unreached: KnownUnreached,
}

impl LearnedFacts {
    pub fn with_every_function_reached() -> Self {
        Self {
            unreached: KnownUnreached::no_function(),
            ..Self::default()
        }
    }

    pub fn knowing(&self, unreached: KnownUnreached) -> Self {
        Self {
            unreached,
            ..self.clone()
        }
    }

    pub fn or_from_nothing<Checked, Refused>(
        &self,
        run: impl Fn(&Self) -> Result<Checked, Refused>,
    ) -> Result<Checked, Refused> {
        run(self).or_else(|refused| {
            if self.sites.is_empty() {
                Err(refused)
            } else {
                run(&self.of_the_program())
            }
        })
    }

    fn of_the_program(&self) -> Self {
        let mut program = Self {
            unreached: self.unreached.clone(),
            ..Self::default()
        };
        let judged = self.sites.private_reads().clone();
        program.sites.judge_private_reads(judged);
        program
    }

    pub(in crate::types) fn sites(&self) -> &SiteFacts {
        &self.sites
    }

    pub(super) fn sites_mut(&mut self) -> &mut SiteFacts {
        &mut self.sites
    }

    pub fn unreached(&self) -> &KnownUnreached {
        &self.unreached
    }

    pub(super) fn unreached_mut(&mut self) -> &mut KnownUnreached {
        &mut self.unreached
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::LearnedFacts;
    use crate::core::BindingId;
    use crate::diagnostic::Diagnostics;
    use crate::source::{SourceId, Span};
    use crate::types::settled_read::{PinnedStruct, SettledRead};
    use crate::types::settlement::PrivateReadVerdict;

    struct RefusedRuns;

    impl RefusedRuns {
        fn site() -> Span {
            Span::new(SourceId::new(0), 0..1)
        }

        fn started_from(learned: &LearnedFacts) -> usize {
            let started = Cell::new(0);
            let refused = learned.or_from_nothing(|_| {
                started.set(started.get() + 1);
                Err::<(), _>(Diagnostics::default())
            });
            assert!(refused.is_err());
            started.get()
        }
    }

    #[test]
    fn a_refused_run_from_nothing_starts_once() {
        assert_eq!(RefusedRuns::started_from(&LearnedFacts::default()), 1);
    }

    #[test]
    fn a_refused_run_from_a_vector_base_starts_again() {
        let mut learned = LearnedFacts::default();
        (learned.sites_mut()).add_vector_bases([RefusedRuns::site()].into_iter().collect());
        assert_eq!(RefusedRuns::started_from(&learned), 2);
    }

    #[test]
    fn a_refused_run_from_a_settled_read_starts_again() {
        let mut learned = LearnedFacts::default();
        let owner = SettledRead::Owner(PinnedStruct::by_value(BindingId::from_index(0)));
        (learned.sites_mut()).settle_reads([(RefusedRuns::site(), owner)].into_iter().collect());
        assert_eq!(RefusedRuns::started_from(&learned), 2);
    }

    #[test]
    fn a_run_from_nothing_still_knows_the_unreached_functions() {
        let mut learned = LearnedFacts::with_every_function_reached();
        (learned.sites_mut()).add_vector_bases([RefusedRuns::site()].into_iter().collect());
        let started_with = RefCell::new(Vec::new());
        let refused = learned.or_from_nothing(|learned| {
            started_with
                .borrow_mut()
                .push(learned.unreached().functions());
            Err::<(), _>(Diagnostics::default())
        });
        assert!(refused.is_err());
        let started_with = started_with.into_inner();
        assert!(Rc::ptr_eq(&started_with[0], &started_with[1]));
    }

    #[test]
    fn a_run_from_nothing_still_knows_the_reads_that_a_passed_run_judged() {
        let mut learned = LearnedFacts::default();
        (learned.sites_mut()).add_vector_bases([RefusedRuns::site()].into_iter().collect());
        (learned.sites_mut()).judge_private_reads(PrivateReadVerdict::of_a_passed_run());
        let read = (Some(BindingId::from_index(0)), RefusedRuns::site());
        let knows_the_read = RefCell::new(Vec::new());
        let refused = learned.or_from_nothing(|learned| {
            let judged = learned.sites().private_reads().judged();
            knows_the_read.borrow_mut().push(judged.contain(read));
            Err::<(), _>(Diagnostics::default())
        });
        assert!(refused.is_err());
        assert_eq!(knows_the_read.into_inner(), [true, true]);
    }
}
