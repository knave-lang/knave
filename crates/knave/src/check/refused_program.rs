use super::refused_runs::RefusedRuns;
use crate::types::{TypedProgram, UnreachedBodies};

pub(super) struct RefusedProgram {
    refusal: RefusedRuns,
    unreached: UnreachedBodies,
}

impl RefusedProgram {
    pub(super) fn new(refusal: RefusedRuns, unreached: UnreachedBodies) -> Self {
        Self { refusal, unreached }
    }

    pub(super) fn judged_by(
        self,
        with_every_function_reached: impl FnOnce() -> Result<TypedProgram, RefusedRuns>,
    ) -> Result<TypedProgram, RefusedRuns> {
        if self.unreached.hold_every_error(self.refusal.diagnostics()) {
            return with_every_function_reached()
                .map_err(|later| self.refusal.unless_only_typed_in(later));
        }
        Err(self.refusal)
    }
}

#[cfg(test)]
mod tests {
    use crate::check::CheckRuns;
    use crate::ownership::EnforcedOwnership;
    use crate::typed_fixtures::TypedSource;
    use crate::types::LearnedFacts;

    const ERROR_IN_AN_UNUSED_CALLER: &str = "
        (defstruct (duo a b) :size a :width b)
        (defstruct shelf :size int :width int)
        (defn total (x) (+ (:size x) (:width x)))
        (defn unused (value) (total (->duo value value)))
        (defn main () (println (total (->duo 1 2))))";

    #[test]
    fn a_refused_first_run_keeps_the_unreached_functions() {
        let source = TypedSource::expand(ERROR_IN_AN_UNUSED_CALLER);
        let mut runs =
            CheckRuns::<EnforcedOwnership>::new(source.program(), LearnedFacts::default());
        let refused = (runs.open_run().err()).expect("the unused caller is refused");
        let unreached = runs.learned.latest.unreached().bodies_in(&runs.graph);
        assert!(unreached.hold_every_error(refused.diagnostics()));
    }
}
