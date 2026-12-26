use rustc_hash::{FxHashMap, FxHashSet};

use super::computed_sources::ComputedSources;
use super::fixity::Fixity;
use super::instantiation::Instantiation;
use super::need::Settling;
use crate::source::Span;

#[derive(Default)]
pub(super) struct InstantiationProgress {
    states: FxHashMap<Span, State>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Use {
    Settles,
    MeetsLiteral,
    Reads,
    Names,
    Matches,
}

impl Use {
    pub(super) fn of(settling: Settling) -> Option<Self> {
        match settling {
            Settling::Settled => Some(Self::Settles),
            Settling::Literal | Settling::LiteralWaits(_) => Some(Self::MeetsLiteral),
            Settling::Read => Some(Self::Reads),
            Settling::Named => Some(Self::Names),
            Settling::MatchedByLiteral | Settling::Matched => Some(Self::Matches),
            Settling::Linked | Settling::Waits(_) | Settling::Open => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    Literal,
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

    pub(super) fn receive(&mut self, instantiation: Instantiation, received: Use) {
        if let Some(state) = self.states.get_mut(&instantiation.span) {
            *state = if instantiation.holds_function {
                state.after_a_use_of_functions(received)
            } else {
                state.after(received)
            };
        }
    }

    pub(super) fn sources_among(&self, instantiations: Vec<Instantiation>) -> ComputedSources {
        let in_state = |state: State| -> Vec<Instantiation> {
            (instantiations.iter().copied())
                .filter(|instantiation| self.states.get(&instantiation.span) == Some(&state))
                .collect()
        };
        ComputedSources::of_open(in_state(State::Waiting))
            .joined(ComputedSources::of_literal(in_state(State::Literal)))
    }

    pub(super) fn fixity_among(&self, instantiations: &[Instantiation]) -> Fixity {
        (instantiations.iter())
            .map(|instantiation| self.fixity_of(instantiation))
            .max()
            .unwrap_or(Fixity::Evident)
    }

    fn fixity_of(&self, instantiation: &Instantiation) -> Fixity {
        match self.states.get(&instantiation.span) {
            Some(State::Waiting) => Fixity::OpenCall,
            Some(State::Read) if instantiation.holds_function => Fixity::OpenCall,
            Some(State::Literal) => Fixity::FallbackLiteral,
            Some(State::Settled | State::Read | State::Written) => Fixity::Evident,
            None => Fixity::Unfixed,
        }
    }

    pub(super) fn is_open(&self, instantiation: &Instantiation) -> bool {
        self.fixity_of(instantiation) != Fixity::Evident
    }

    pub(super) fn into_unsettled(self) -> FxHashSet<Span> {
        (self.states.into_iter())
            .filter(|(_, state)| !matches!(state, State::Settled | State::Literal))
            .map(|(span, _)| span)
            .collect()
    }
}

impl State {
    fn after_a_use_of_functions(self, received: Use) -> Self {
        match (received, self) {
            (Use::Settles | Use::MeetsLiteral, Self::Waiting | Self::Read) => Self::Settled,
            _ => self.after(received),
        }
    }

    fn after(self, received: Use) -> Self {
        match (received, self) {
            (Use::Settles, Self::Waiting | Self::Literal) => Self::Settled,
            (Use::MeetsLiteral, Self::Waiting) => Self::Literal,
            (Use::Reads, Self::Waiting) => Self::Read,
            (Use::Names, Self::Waiting | Self::Literal) => Self::Read,
            (Use::Matches, Self::Waiting | Self::Read) => Self::Written,
            _ => self,
        }
    }
}
