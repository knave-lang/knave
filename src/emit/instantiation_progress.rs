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
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    Settled,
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

    pub(super) fn settle_if_waiting(&mut self, instantiation: Instantiation) {
        self.decide(instantiation, State::Settled);
    }

    pub(super) fn write_if_waiting(&mut self, instantiation: Instantiation) {
        self.decide(instantiation, State::Written);
    }

    fn decide(&mut self, instantiation: Instantiation, decided: State) {
        if let Some(state) = self.states.get_mut(&instantiation.span)
            && *state == State::Waiting
        {
            *state = decided;
        }
    }

    pub(super) fn write_every_waiting(&mut self) {
        for state in self.states.values_mut() {
            if *state == State::Waiting {
                *state = State::Written;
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
