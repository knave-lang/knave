use super::set_aside_facts::SetAsideFacts;
use crate::types::checker::TypeChecker;
use crate::types::component::ComponentCheck;
use crate::types::graph::Definition;

pub(super) struct BodyProbe<'c, 'd> {
    checker: &'c mut TypeChecker,
    members: &'d [&'d Definition<'d>],
}

impl<'c, 'd> BodyProbe<'c, 'd> {
    pub(super) fn new(checker: &'c mut TypeChecker, members: &'d [&'d Definition<'d>]) -> Self {
        Self { checker, members }
    }

    pub(super) fn fails_undeclared(&mut self, candidate: &Definition) -> bool {
        let declared = (self.checker.collected.signatures).remove(&candidate.binding);
        self.record_facts_of(candidate);
        let fails = self.fails();
        let declaration = declared.map(|signature| (candidate.binding, signature));
        self.checker.collected.signatures.extend(declaration);
        self.record_facts_of(candidate);
        fails
    }

    fn record_facts_of(&mut self, definition: &Definition) {
        (self.checker.definition_facts()).record(std::slice::from_ref(definition));
    }

    fn fails(&mut self) -> bool {
        let outside = SetAsideFacts::take(self.checker);
        ComponentCheck::new(self.checker, self.members).check();
        let fails = outside.fails_inside(self.checker);
        outside.restore(self.checker, self.members);
        fails
    }
}
