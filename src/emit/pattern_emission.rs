use super::fragment::{Code, Fragment, Precedence};
use super::let_statement::LetStatement;
use super::prologue::Prologue;

pub(super) struct PatternEmission {
    pub code: Code,
    pub guards: Vec<Code>,
    pub prologue: Vec<Prologue>,
}

impl PatternEmission {
    pub(super) fn bound_to(self, value: Code) -> (Vec<Fragment>, Vec<Prologue>) {
        let pattern = self.code.text();
        if let [Prologue::Assign { name, matched, .. }] = self.prologue.as_slice()
            && *matched == pattern
        {
            let assignment = vec![Code::atom(format!("{name} = ")), value, Code::atom(";")];
            let assignment = Code::joined(assignment, Precedence::Operator);
            return (assignment.fragments, Vec::new());
        }
        let statement = LetStatement::new(pattern, value);
        (statement.fragments(), self.prologue)
    }
}
