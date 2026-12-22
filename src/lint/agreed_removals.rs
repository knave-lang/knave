use rustc_hash::FxHashSet;

use super::declaration_key::DeclarationKey;
use super::keyed_candidates::KeyedCandidates;
use super::linted_program::LintedProgram;
use super::program_position::ProgramPosition;
use super::removal::Removal;
use super::trial_candidate::TrialCandidate;
use crate::core::BindingId;

pub trait ProgramRemovals {
    type Candidate: TrialCandidate;
    type Kept;

    fn removal(
        &mut self,
        position: ProgramPosition,
        linted: &mut LintedProgram<'_>,
        tried: Vec<BindingId>,
    ) -> Removal<Self::Kept>;
}

pub struct AgreedRemovals<'k, Candidate, Kept> {
    removals: Vec<ProgramRemoval<'k, Candidate, Kept>>,
    unrefused: Vec<DeclarationKey>,
}

struct ProgramRemoval<'k, Candidate, Kept> {
    keyed: &'k KeyedCandidates<Candidate>,
    removal: Removal<Kept>,
}

pub struct WarnedRemoval<'k, Candidate, Kept> {
    pub candidates: Vec<&'k Candidate>,
    pub kept: Option<Kept>,
}

impl<'k, Candidate: TrialCandidate, Kept> AgreedRemovals<'k, Candidate, Kept> {
    pub fn settle<Search>(
        search: &mut Search,
        programs: &mut [LintedProgram<'_>],
        keyed: &'k [KeyedCandidates<Candidate>],
    ) -> Self
    where
        Search: ProgramRemovals<Candidate = Candidate, Kept = Kept>,
    {
        let mut tried = Self::tried_keys(keyed);
        let mut rounds = RoundSearch { search, keyed };
        loop {
            let round = rounds.round(programs, &tried);
            if !round.removes_a_refused_key() {
                return round;
            }
            tried = round.unrefused;
        }
    }

    pub fn warned_once(self) -> Vec<WarnedRemoval<'k, Candidate, Kept>> {
        let Self {
            removals,
            unrefused,
        } = self;
        let mut warned_keys: FxHashSet<&DeclarationKey> = FxHashSet::default();
        removals
            .into_iter()
            .map(|program| {
                let warned: Vec<BindingId> = program
                    .keyed
                    .iter()
                    .filter(|(_, key)| unrefused.contains(key) && warned_keys.insert(key))
                    .map(|(candidate, _)| candidate.binding())
                    .collect();
                WarnedRemoval {
                    candidates: program.keyed.bound_to(&warned),
                    kept: program.removal.kept,
                }
            })
            .collect()
    }

    fn tried_keys(keyed: &[KeyedCandidates<Candidate>]) -> Vec<DeclarationKey> {
        let every_candidate = || keyed.iter().flat_map(KeyedCandidates::iter);
        let untried: FxHashSet<&DeclarationKey> = every_candidate()
            .filter(|(candidate, _)| !candidate.needs_a_trial())
            .map(|(_, key)| key)
            .collect();
        let mut tried = Vec::new();
        for (_, key) in every_candidate() {
            if !untried.contains(key) && !tried.contains(key) {
                tried.push(key.clone());
            }
        }
        tried
    }

    fn removes_a_refused_key(&self) -> bool {
        self.removals
            .iter()
            .any(|removal| removal.removes_any_but(&self.unrefused))
    }
}

struct RoundSearch<'s, 'k, Search: ProgramRemovals> {
    search: &'s mut Search,
    keyed: &'k [KeyedCandidates<Search::Candidate>],
}

impl<'k, Search: ProgramRemovals> RoundSearch<'_, 'k, Search> {
    fn round(
        &mut self,
        programs: &mut [LintedProgram<'_>],
        tried: &[DeclarationKey],
    ) -> AgreedRemovals<'k, Search::Candidate, Search::Kept> {
        let mut unrefused = tried.to_vec();
        let mut removals = Vec::new();
        for (position, (linted, keyed)) in programs.iter_mut().zip(self.keyed).enumerate() {
            let tried_here = keyed.tried_among(&unrefused);
            let removal = self
                .search
                .removal(ProgramPosition::nth(position), linted, tried_here);
            let program_removal = ProgramRemoval { keyed, removal };
            unrefused.retain(|key| !program_removal.refuses(key));
            removals.push(program_removal);
        }
        AgreedRemovals {
            removals,
            unrefused,
        }
    }
}

impl<Candidate: TrialCandidate, Kept> ProgramRemoval<'_, Candidate, Kept> {
    fn refuses(&self, key: &DeclarationKey) -> bool {
        self.removed_keys()
            .any(|(candidate, removed)| candidate == key && !removed)
    }

    fn removes_any_but(&self, kept: &[DeclarationKey]) -> bool {
        self.removed_keys()
            .any(|(candidate, removed)| removed && !kept.contains(candidate))
    }

    fn removed_keys(&self) -> impl Iterator<Item = (&DeclarationKey, bool)> {
        self.keyed
            .iter()
            .map(|(candidate, key)| (key, self.removal.removable.contains(&candidate.binding())))
    }
}
