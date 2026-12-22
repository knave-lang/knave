use super::Instance;
use crate::source::Span;

pub(super) struct InstantiationStep {
    pub(super) instance: Instance,
    pub(super) site: Span,
    pub(super) caller: Option<usize>,
}

pub(super) struct InstantiationPath<'s> {
    steps: Vec<&'s InstantiationStep>,
}

impl<'s> InstantiationPath<'s> {
    const RUST_RECURSION_LIMIT: usize = 128;
    const TYPE_SIZE_LIMIT: usize = 65_536;

    pub(super) fn to(last: usize, all: &'s [InstantiationStep]) -> Self {
        let callers = std::iter::successors(Some(&all[last]), |step| Some(&all[step.caller?]));
        let mut steps: Vec<&InstantiationStep> = callers.collect();
        steps.reverse();
        Self { steps }
    }

    pub(super) fn steps(&self) -> &[&'s InstantiationStep] {
        &self.steps
    }

    pub(super) fn is_endless(&self) -> bool {
        let Some((last, earlier)) = self.steps.split_last() else {
            return false;
        };
        let definition = last.instance.definition();
        let around = earlier
            .iter()
            .filter(|step| step.instance.definition() == definition);
        let depth = around.count();
        depth > Self::RUST_RECURSION_LIMIT
            || (depth > 0 && last.instance.size() > Self::TYPE_SIZE_LIMIT)
    }
}
