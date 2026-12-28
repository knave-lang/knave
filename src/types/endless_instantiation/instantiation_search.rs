use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{
    AggregateTypes, BodyNeeds, CompiledBodies, EmittedCalls, Implementations, Instance,
    InstantiationPath, InstantiationStep, Need, NeededInstances, PassedInstance, SoughtUses,
};
use crate::core::BindingId;
use crate::types::function_uses::NamedUse;
use crate::types::lent_places::LentPlaces;
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(super) struct InstantiationSearch<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
    bodies: FxHashMap<BindingId, Rc<[Need]>>,
    sought: SoughtUses<'p>,
    visited: FxHashSet<Instance>,
    steps: Vec<InstantiationStep>,
    pending: Vec<InstantiationStep>,
}

impl<'p> InstantiationSearch<'p> {
    pub(super) fn from<'d>(
        definitions: impl IntoIterator<Item = &'d TypedDefinition>,
        program: &'p TypedProgram,
        implementations: &'p Implementations<'p>,
    ) -> Self {
        let first = definitions.into_iter().map(|definition| InstantiationStep {
            instance: Instance::of(definition, &definition.scheme.body),
            site: definition.span,
            caller: None,
        });
        Self {
            program,
            implementations,
            bodies: FxHashMap::default(),
            sought: SoughtUses::Compiled(CompiledBodies::new(program, implementations)),
            visited: FxHashSet::default(),
            steps: Vec::new(),
            pending: first.collect(),
        }
    }

    pub(super) fn through_every_use(self) -> Self {
        Self {
            sought: SoughtUses::Every,
            ..self
        }
    }

    pub(super) fn run(&mut self) -> Option<InstantiationPath<'_>> {
        let last = self.limiting_step()?;
        Some(InstantiationPath::to(last, &self.steps))
    }

    pub(super) fn instances(&self) -> impl Iterator<Item = &Instance> {
        self.steps.iter().map(|step| &step.instance)
    }

    pub(super) fn passed_instances(&self) -> Vec<PassedInstance> {
        let bodies = self.bodies.iter();
        bodies
            .flat_map(|(enclosing, needs)| needs.iter().map(move |need| (*enclosing, need)))
            .flat_map(|(enclosing, need)| self.instances_passed_by(enclosing, need))
            .collect()
    }

    fn instances_passed_by(&self, enclosing: BindingId, need: &Need) -> Vec<PassedInstance> {
        let copies = self.program.ownership.field_copies.started();
        let used = (need.target().definition()).map(|used| copies.reader_of(used));
        let passed = self.needed().by(need).into_iter().map(|needed| {
            let passed_by = NamedUse {
                used,
                named_at: need.site().named_at,
                enclosing,
                call: needed.site,
            };
            PassedInstance {
                instance: needed.instance,
                passed_by,
            }
        });
        passed.collect()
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
        let Some(definition) = self.implementations.definition(instance.definition()) else {
            return;
        };
        let replacements = instance.replacements(&definition.scheme.params);
        for need in self.body_needs(definition).iter().rev() {
            let need = need.substituted(&replacements);
            let needed = self.needed().by(&need).into_iter();
            self.pending.extend(needed.map(|needed| InstantiationStep {
                instance: needed.instance,
                site: needed.site,
                caller: Some(caller),
            }));
        }
    }

    fn body_needs(&mut self, definition: &'p TypedDefinition) -> Rc<[Need]> {
        let (program, implementations) = (self.program, self.implementations);
        let sought = &mut self.sought;
        let needs = self.bodies.entry(definition.binding);
        Rc::clone(needs.or_insert_with(|| {
            let types = AggregateTypes::new(program);
            let places = LentPlaces::new(program);
            let calls = EmittedCalls::new(program, implementations);
            let uses = sought.within(definition);
            let found = BodyNeeds::new(types, places, calls).of(&definition.value, uses);
            found.into()
        }))
    }

    fn needed(&self) -> NeededInstances<'p> {
        NeededInstances::new(self.program, self.implementations)
    }
}
