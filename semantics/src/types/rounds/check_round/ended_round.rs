use crate::expand::Program;
use crate::types::collections::UnsettledCollections;
use crate::types::instantiation::KnownUnreached;
use crate::types::program::DefinitionGraph;
use crate::types::rounds::CheckRound;
use crate::types::typed::TypedProgram;

pub(in crate::types) struct EndedRound {
    round: CheckRound,
    collections: UnsettledCollections,
}

impl EndedRound {
    pub(in crate::types) fn new(round: CheckRound, collections: UnsettledCollections) -> Self {
        Self { round, collections }
    }

    pub(in crate::types) fn typed(&self) -> Option<&TypedProgram> {
        self.round.typed()
    }

    pub(in crate::types) fn recording(self, unreached: &KnownUnreached) -> Self {
        Self {
            round: self.round.recording(unreached),
            ..self
        }
    }

    pub(in crate::types) fn settled(
        self,
        program: &Program,
        graph: &DefinitionGraph,
    ) -> CheckRound {
        match self.round {
            CheckRound::Checked(typed) => self.collections.round(Ok(*typed), program, graph),
            ended => ended,
        }
    }
}
