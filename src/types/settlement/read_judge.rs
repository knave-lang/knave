use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::changed_places::ChangedPlaces;
use super::passed_struct::PassedStruct;
use super::passing_code::PassingCode;
use super::private_read_verdict::PrivateReadVerdict;
use super::read_passages::ReadPassages;
use super::refused_read::RefusedRead;
use crate::core::{BindingId, FieldLabel};
use crate::types::definition_table::DefinitionTable;
use crate::types::fields::PossiblyPrivateRead;
use crate::types::ty::{GenericId, Type};

type ReadByName = (GenericId, Rc<str>, BindingId);

pub(super) struct ReadJudge<'p> {
    code: PassingCode<'p>,
    changed: ChangedPlaces<'p>,
    passages: ReadPassages<'p>,
    refused: FxHashSet<ReadByName>,
    verdict: PrivateReadVerdict,
}

impl<'p> ReadJudge<'p> {
    pub(super) fn new(
        code: PassingCode<'p>,
        definitions: &'p DefinitionTable<'p>,
        passages: ReadPassages<'p>,
    ) -> Self {
        Self {
            code,
            changed: ChangedPlaces::new(definitions),
            passages,
            refused: FxHashSet::default(),
            verdict: PrivateReadVerdict::default(),
        }
    }

    pub(super) fn verdict_after(
        mut self,
        known: PrivateReadVerdict,
        reads: &[PossiblyPrivateRead],
    ) -> PrivateReadVerdict {
        self.verdict = known;
        for read in reads {
            self.verdict.judge(read.by_name_in_member());
            self.refuse_hidden(read);
        }
        self.verdict
    }

    fn refuse_hidden(&mut self, read: &PossiblyPrivateRead) {
        match read.owner() {
            Type::Named(owner, _) if self.code.hides(*owner, read.label()) => {
                self.refuse_at_label(read.label(), *owner);
            }
            Type::Generic(parameter) => self.refuse_passed_to(*parameter, read),
            _ => {}
        }
    }

    fn refuse_passed_to(&mut self, parameter: GenericId, read: &PossiblyPrivateRead) {
        let hidden = self.hidden_passed_to(parameter, read.label());
        if hidden.is_empty() {
            return;
        }
        if self.changed.include(read) {
            for passed in &hidden {
                self.refuse_at_label(read.label(), passed.owner);
            }
        } else {
            self.refuse_unseen(parameter, read.label(), &hidden);
        }
    }

    fn hidden_passed_to(&self, parameter: GenericId, label: &FieldLabel) -> Vec<PassedStruct> {
        let passed = self.passages.to(parameter).fixing.into_iter();
        let mut hidden: Vec<_> = passed
            .map(|((owner, arguments), passed_by)| PassedStruct {
                owner,
                arguments,
                passed_by,
            })
            .filter(|passed| self.code.hides(passed.owner, label))
            .collect();
        hidden.sort_by_key(|passed| (passed.passed_by.call, passed.owner));
        hidden
    }

    fn refuse_at_label(&mut self, label: &FieldLabel, owner: BindingId) {
        self.verdict.refuse(RefusedRead::at_label(label, owner));
    }

    fn refuse_unseen(&mut self, parameter: GenericId, label: &FieldLabel, hidden: &[PassedStruct]) {
        for passed in hidden {
            if self.code.sees(passed, &label.name) {
                continue;
            }
            let read = (parameter, Rc::clone(&label.name), passed.owner);
            if self.refused.insert(read) {
                let call = passed.passed_by.call;
                (self.verdict).refuse(RefusedRead::at_call(label, passed.owner, call));
            }
        }
    }
}
