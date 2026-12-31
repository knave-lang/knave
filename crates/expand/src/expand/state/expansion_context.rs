use crate::core::ModuleId;
use crate::expand::running_calls::RunningCalls;
use crate::reader::Form;
use crate::scope::Phase;

#[derive(Default)]
pub(in crate::expand) struct ExpansionContext {
    pub(in crate::expand) module: Option<ModuleId>,
    pub(in crate::expand) phase: Phase,
    pub(in crate::expand) macro_depth: MacroDepth,
    pub(in crate::expand) nesting: NestingDepth,
    pub(in crate::expand) running_calls: RunningCalls,
}

#[derive(Default)]
pub(in crate::expand) struct MacroDepth {
    enclosing_expansions: usize,
}

impl MacroDepth {
    pub(in crate::expand) fn enter(&mut self) {
        self.enclosing_expansions += 1;
    }

    pub(in crate::expand) fn leave(&mut self) {
        self.enclosing_expansions -= 1;
    }

    pub(in crate::expand) fn reaches(&self, limit: usize) -> bool {
        self.enclosing_expansions >= limit
    }
}

#[derive(Default)]
pub(in crate::expand) struct NestingDepth {
    enclosing_forms: usize,
}

impl NestingDepth {
    pub(in crate::expand) fn enter(&mut self) {
        self.enclosing_forms += 1;
    }

    pub(in crate::expand) fn leave(&mut self) {
        self.enclosing_forms -= 1;
    }

    pub(in crate::expand) fn is_at_limit(&self) -> bool {
        self.enclosing_forms == Form::NESTING_LIMIT
    }
}

#[cfg(test)]
mod tests {
    use super::{MacroDepth, NestingDepth};
    use crate::reader::Form;

    #[test]
    fn a_macro_depth_reaches_a_limit_after_that_many_expansions() {
        let mut depth = MacroDepth::default();
        depth.enter();
        assert!(!depth.reaches(2));
        depth.enter();
        assert!(depth.reaches(2));
    }

    #[test]
    fn a_macro_depth_below_a_limit_again_does_not_reach_it() {
        let mut depth = MacroDepth::default();
        depth.enter();
        depth.leave();
        assert!(!depth.reaches(1));
    }

    #[test]
    fn a_nesting_is_at_its_limit_only_after_that_many_forms() {
        let mut nesting = NestingDepth::default();
        (1..Form::NESTING_LIMIT).for_each(|_| nesting.enter());
        assert!(!nesting.is_at_limit());
        nesting.enter();
        assert!(nesting.is_at_limit());
        nesting.leave();
        assert!(!nesting.is_at_limit());
    }
}
