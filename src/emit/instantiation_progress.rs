use rustc_hash::{FxHashMap, FxHashSet};

use crate::source::Span;

#[derive(Default)]
pub(super) struct InstantiationProgress {
    states: FxHashMap<Span, State>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Instantiation {
    pub(super) span: Span,
    pub(super) is_whole_type: bool,
    pub(super) holds_function: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    Settled,
    Read,
    Written,
}

impl InstantiationProgress {
    pub(super) fn write(&mut self, instantiation: Instantiation) {
        self.states.insert(instantiation.span, State::Written);
    }

    pub(super) fn wait(&mut self, instantiation: Instantiation) {
        self.states
            .entry(instantiation.span)
            .and_modify(|state| *state = State::Written)
            .or_insert(State::Waiting);
    }

    pub(super) fn settle_if_open(&mut self, instantiation: Instantiation) {
        self.decide(instantiation, State::Settled, |state| {
            state == State::Waiting || (state == State::Read && instantiation.holds_function)
        });
    }

    pub(super) fn read_if_waiting(&mut self, instantiation: Instantiation) {
        self.decide(instantiation, State::Read, |state| state == State::Waiting);
    }

    pub(super) fn write_if_unsettled(&mut self, instantiation: Instantiation) {
        self.decide(instantiation, State::Written, |state| {
            state != State::Settled
        });
    }

    fn decide(
        &mut self,
        instantiation: Instantiation,
        decided: State,
        is_undecided: impl Fn(State) -> bool,
    ) {
        if let Some(state) = self.states.get_mut(&instantiation.span)
            && is_undecided(*state)
        {
            *state = decided;
        }
    }

    pub(super) fn read_every_waiting(&mut self) {
        for state in self.states.values_mut() {
            if *state == State::Waiting {
                *state = State::Read;
            }
        }
    }

    pub(super) fn into_unsettled(self) -> FxHashSet<Span> {
        (self.states.into_iter())
            .filter(|(_, state)| *state != State::Settled)
            .map(|(span, _)| span)
            .collect()
    }
}
