use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};

use super::passage_sources::PassageSources;
use super::passed_struct::PassedStruct;
use super::read_passages::ReadPassages;
use super::read_trail::ReadTrail;
use crate::types::function_uses::StructPassage;
use crate::types::ty::{GenericId, Type};
use crate::types::unborrowed::Unborrowed;

pub(super) struct PassageSearch<'p> {
    sources: PassageSources<'p>,
    entered: FxHashSet<GenericId>,
    to_enter: Vec<GenericId>,
    to_pass_on: Vec<(GenericId, PassedStruct, ReadTrail)>,
    passed_on_to: FxHashMap<GenericId, FxHashSet<GenericId>>,
    found: FxHashMap<GenericId, FxHashMap<PassedStruct, ReadTrail>>,
}

impl<'p> PassageSearch<'p> {
    pub(super) fn new(sources: PassageSources<'p>) -> Self {
        Self {
            sources,
            entered: FxHashSet::default(),
            to_enter: Vec::new(),
            to_pass_on: Vec::new(),
            passed_on_to: FxHashMap::default(),
            found: FxHashMap::default(),
        }
    }

    pub(super) fn reaching(mut self, parameters: impl Iterator<Item = GenericId>) -> ReadPassages {
        for parameter in parameters {
            self.request(parameter);
        }
        loop {
            if let Some(parameter) = self.to_enter.pop() {
                self.enter(parameter);
            } else if let Some((parameter, passed, trail)) = self.to_pass_on.pop() {
                self.pass_on(parameter, &passed, &trail);
                self.pass_on_fields(parameter, &passed, &trail);
            } else {
                return ReadPassages::new(self.found);
            }
        }
    }

    fn request(&mut self, parameter: GenericId) {
        if self.entered.insert(parameter) {
            self.to_enter.push(parameter);
        }
    }

    fn enter(&mut self, parameter: GenericId) {
        for (given, passed_by) in self.sources.given_to(parameter) {
            self.give(parameter, (&given, passed_by), ReadTrail::default());
        }
        let callers: Vec<_> = self.sources.callers_giving_to_impl(parameter).collect();
        for caller in callers {
            self.link(caller, parameter);
        }
        let holders: Vec<_> = self.sources.holders_of(parameter).collect();
        for holder in holders {
            self.request(holder);
        }
    }

    fn give(
        &mut self,
        parameter: GenericId,
        (given, passed_by): (&Type, StructPassage),
        trail: ReadTrail,
    ) {
        match Unborrowed::of(given) {
            Type::Named(owner, arguments) => {
                let passed = PassedStruct {
                    owner: *owner,
                    arguments: arguments.clone(),
                    passed_by,
                };
                self.add(parameter, passed, trail);
            }
            Type::Generic(caller) => self.link(*caller, parameter),
            _ => {}
        }
    }

    fn link(&mut self, caller: GenericId, parameter: GenericId) {
        self.request(caller);
        if self
            .passed_on_to
            .entry(caller)
            .or_default()
            .insert(parameter)
        {
            for (passed, trail) in self.found.get(&caller).cloned().unwrap_or_default() {
                self.add(parameter, passed, trail);
            }
        }
    }

    fn add(&mut self, parameter: GenericId, passed: PassedStruct, trail: ReadTrail) {
        let found = self.found.entry(parameter).or_default();
        if let Entry::Vacant(unknown) = found.entry(passed) {
            let passed = unknown.key().clone();
            unknown.insert(trail.clone());
            self.to_pass_on.push((parameter, passed, trail));
        }
    }

    fn pass_on(&mut self, parameter: GenericId, passed: &PassedStruct, trail: &ReadTrail) {
        let receivers = self.passed_on_to.get(&parameter).cloned();
        for receiver in receivers.unwrap_or_default() {
            self.add(receiver, passed.clone(), trail.clone());
        }
    }

    fn pass_on_fields(&mut self, parameter: GenericId, holder: &PassedStruct, trail: &ReadTrail) {
        if trail.passes_through(parameter) {
            return;
        }
        for (read, given) in self.sources.read_from(parameter, holder) {
            let trail = trail.then_through(parameter);
            self.give(read, (&given, holder.passed_by), trail);
        }
    }
}
