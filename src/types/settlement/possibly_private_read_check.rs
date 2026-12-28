use rustc_hash::FxHashSet;

use super::passing_code::PassingCode;
use super::private_read_verdict::PrivateReadVerdict;
use super::read_passages::ReadPassages;
use super::refused_read::RefusedRead;
use crate::core::{BindingId, FieldLabel};
use crate::expand::Program;
use crate::types::fields::PossiblyPrivateRead;
use crate::types::function_uses::NamedUse;
use crate::types::graph::DefinitionGraph;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;

pub(in crate::types) struct PossiblyPrivateReadCheck<'p> {
    program: &'p Program,
    graph: &'p DefinitionGraph<'p>,
    typed: &'p TypedProgram,
}

struct ReadJudge<'p> {
    typed: &'p TypedProgram,
    code: PassingCode<'p>,
    passages: ReadPassages<'p>,
    known: PrivateReadVerdict,
    verdict: PrivateReadVerdict,
}

impl<'p> PossiblyPrivateReadCheck<'p> {
    pub(in crate::types) fn new(
        program: &'p Program,
        graph: &'p DefinitionGraph<'p>,
        typed: &'p TypedProgram,
    ) -> Self {
        Self {
            program,
            graph,
            typed,
        }
    }

    pub(in crate::types) fn verdict_after(&self, known: PrivateReadVerdict) -> PrivateReadVerdict {
        let possibly_private = &self.typed.pending_checks.possibly_private_reads;
        if possibly_private.is_empty() {
            return known;
        }
        self.judge_after(known).verdict_on(possibly_private)
    }

    fn judge_after(&self, known: PrivateReadVerdict) -> ReadJudge<'p> {
        ReadJudge {
            typed: self.typed,
            code: PassingCode::new(self.program, self.typed),
            passages: ReadPassages::of(self.program, self.graph, self.typed),
            verdict: known.clone(),
            known,
        }
    }
}

impl ReadJudge<'_> {
    fn verdict_on(mut self, reads: &[PossiblyPrivateRead]) -> PrivateReadVerdict {
        let mut judged = FxHashSet::default();
        for read in reads {
            self.verdict.judge(read.by_name_in_member());
            for refused in self.refused(read) {
                if judged.insert((read.source(), refused.owner())) {
                    self.verdict.refuse(refused);
                }
            }
        }
        self.verdict
    }

    fn refused(&mut self, read: &PossiblyPrivateRead) -> Vec<RefusedRead> {
        match read.owner() {
            Type::Named(owner, _) if self.is_hidden(*owner, read.label()) => {
                vec![RefusedRead::at_label(read.label(), *owner)]
            }
            Type::Generic(generic) => self.refused_passages(*generic, read.label()),
            _ => Vec::new(),
        }
    }

    fn refused_passages(&mut self, generic: GenericId, label: &FieldLabel) -> Vec<RefusedRead> {
        let passages = self.passages.to(generic);
        self.verdict.relay(passages.relaying);
        let mut hidden = passages.fixing;
        hidden.retain(|((owner, _), _)| self.is_hidden(*owner, label));
        if !hidden.is_empty() && self.changes_a_field(generic) {
            let owners = hidden.into_iter().map(|((owner, _), _)| owner);
            return owners
                .map(|owner| RefusedRead::at_label(label, owner))
                .collect();
        }
        hidden.retain(|((owner, _), passed_by)| self.is_refused(*owner, label, passed_by));
        hidden.sort_by_key(|(_, passed_by)| passed_by.call);
        (hidden.into_iter())
            .map(|((owner, _), passed_by)| RefusedRead::at_call(label, owner, passed_by.call))
            .collect()
    }

    fn is_hidden(&self, owner: BindingId, label: &FieldLabel) -> bool {
        let private = &self.typed.declarations.types().private_structs;
        private.hide(owner, label)
    }

    fn changes_a_field(&self, generic: GenericId) -> bool {
        (self.passages.readers_over(generic).iter()).any(|reader| self.code.changes_a_field(reader))
    }

    fn is_refused(&self, owner: BindingId, label: &FieldLabel, passed_by: &NamedUse) -> bool {
        !self.known.is_relayed_by(passed_by) && !self.code.sees(owner, &label.name, passed_by)
    }
}
