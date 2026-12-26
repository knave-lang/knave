use super::call_runs::ArgumentRun;

pub struct PassedArgument {
    pub run: ArgumentRun,
    pub is_held: bool,
    pub starts_the_hold: bool,
}

#[derive(Default)]
pub struct HeldPastCall {
    is_held_by_the_next_argument: bool,
    is_held_at_the_end: bool,
}

impl HeldPastCall {
    pub fn of_a_held_value() -> Self {
        Self {
            is_held_by_the_next_argument: true,
            is_held_at_the_end: true,
        }
    }

    pub fn pass(&mut self, argument: PassedArgument) {
        if argument.is_held {
            self.is_held_by_the_next_argument = true;
            self.is_held_at_the_end |= argument.starts_the_hold;
        } else {
            self.is_held_by_the_next_argument &= !argument.run.precedes_later_arguments;
            self.is_held_at_the_end &= !argument.run.precedes_the_end;
        }
    }

    pub fn is_held_by_the_next_argument(&self) -> bool {
        self.is_held_by_the_next_argument
    }

    pub fn is_held_at_the_end(&self) -> bool {
        self.is_held_at_the_end
    }
}

#[cfg(test)]
mod tests {
    use super::{HeldPastCall, PassedArgument};
    use crate::emit::local_reads::call_runs::{ArgumentRun, ArgumentVisit};

    #[derive(Clone, Copy)]
    enum Change {
        Kept,
        Replaced,
        Started,
    }

    struct CallFixture;

    impl CallFixture {
        const EVALUATED: (bool, bool) = (true, true);
        const EVALUATED_BY_THE_END: (bool, bool) = (false, true);
        const EVALUATED_BEFORE_THE_NEXT: (bool, bool) = (true, false);
        const SKIPPABLE: (bool, bool) = (false, false);

        fn held(arguments: &[(Change, (bool, bool))]) -> (bool, bool) {
            let mut held = HeldPastCall::of_a_held_value();
            for (change, precedes) in arguments {
                held.pass(PassedArgument {
                    run: ArgumentRun {
                        visit: ArgumentVisit::Once,
                        precedes_later_arguments: precedes.0,
                        precedes_the_end: precedes.1,
                    },
                    is_held: !matches!(change, Change::Replaced),
                    starts_the_hold: matches!(change, Change::Started),
                });
            }
            (
                held.is_held_by_the_next_argument(),
                held.is_held_at_the_end(),
            )
        }
    }

    #[test]
    fn a_replacement_counts_where_the_text_always_evaluates_it() {
        let held = |precedes| CallFixture::held(&[(Change::Replaced, precedes)]);
        assert_eq!(held(CallFixture::EVALUATED), (false, false));
        assert_eq!(held(CallFixture::EVALUATED_BY_THE_END), (true, false));
        assert_eq!(held(CallFixture::EVALUATED_BEFORE_THE_NEXT), (false, true));
        assert_eq!(held(CallFixture::SKIPPABLE), (true, true));
    }

    #[test]
    fn an_argument_that_changes_nothing_starts_no_hold_at_the_end() {
        let replaced = (Change::Replaced, CallFixture::EVALUATED_BY_THE_END);
        let kept = (Change::Kept, CallFixture::EVALUATED);
        assert_eq!(CallFixture::held(&[replaced, kept]), (true, false));
    }

    #[test]
    fn an_argument_that_stores_the_value_again_holds_it_at_the_end() {
        let replaced = (Change::Replaced, CallFixture::EVALUATED);
        let started = (Change::Started, CallFixture::EVALUATED);
        assert_eq!(CallFixture::held(&[replaced, started]), (true, true));
    }
}
