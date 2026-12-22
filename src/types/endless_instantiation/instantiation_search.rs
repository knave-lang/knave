use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{
    BodyNeeds, EmittedTypes, Instance, InstantiationPath, InstantiationStep, Need, NeededInstances,
};
use crate::core::BindingId;
use crate::types::typed::TypedDefinition;

pub(super) struct InstantiationSearch<'p> {
    needed: NeededInstances<'p>,
    types: EmittedTypes<'p>,
    bodies: FxHashMap<BindingId, Rc<[Need]>>,
    visited: FxHashSet<Instance>,
    steps: Vec<InstantiationStep>,
    pending: Vec<InstantiationStep>,
}

impl<'p> InstantiationSearch<'p> {
    pub(super) fn from(
        entry: &TypedDefinition,
        needed: NeededInstances<'p>,
        types: EmittedTypes<'p>,
    ) -> Self {
        let first = InstantiationStep {
            instance: Instance::of(entry, &entry.scheme.body),
            site: entry.span,
            caller: None,
        };
        Self {
            needed,
            types,
            bodies: FxHashMap::default(),
            visited: FxHashSet::default(),
            steps: Vec::new(),
            pending: vec![first],
        }
    }

    pub(super) fn run(&mut self) -> Option<InstantiationPath<'_>> {
        let last = self.limiting_step()?;
        Some(InstantiationPath::to(last, &self.steps))
    }

    fn limiting_step(&mut self) -> Option<usize> {
        while let Some(step) = self.pending.pop() {
            if !self.visited.insert(step.instance.clone()) {
                continue;
            }
            let last = self.steps.len();
            self.steps.push(step);
            if self.reaches_a_limit(last) {
                return Some(last);
            }
            self.enter(last);
        }
        None
    }

    fn reaches_a_limit(&self, last: usize) -> bool {
        let is_generic = !self.steps[last].instance.arguments().is_empty();
        is_generic && InstantiationPath::to(last, &self.steps).reaches_a_limit()
    }

    fn enter(&mut self, caller: usize) {
        let instance = &self.steps[caller].instance;
        let Some(definition) = self.needed.definition(instance) else {
            return;
        };
        let replacements = instance.replacements(definition);
        for need in self.body_needs(definition).iter().rev() {
            let need = need.substituted(&replacements);
            let needed = self.needed.by(&need).into_iter();
            self.pending.extend(needed.map(|needed| InstantiationStep {
                instance: needed.instance,
                site: needed.site,
                caller: Some(caller),
            }));
        }
    }

    fn body_needs(&mut self, definition: &TypedDefinition) -> Rc<[Need]> {
        let types = self.types;
        let needs = self.bodies.entry(definition.binding);
        Rc::clone(needs.or_insert_with(|| BodyNeeds::of(&definition.value, types).into()))
    }
}
