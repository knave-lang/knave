use rustc_hash::{FxHashMap, FxHashSet};

use crate::ownership::text::class_role::ClassRole;
use crate::ownership::text::elements::generic_elements::GenericElements;
use crate::ownership::text::flow::Flow;
use crate::ownership::text::need::Need;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::reaching_text::ReachingText;
use crate::ownership::text::representation::Representation;
use crate::ownership::text::slot_classes::SlotClasses;
use crate::ownership::text::slot_classes::class_roles::ClassRoles;
use crate::ownership::text::source::Source;
use crate::ownership::text::text_facts::TextFacts;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Agreement {
    On(Representation),
    Disputed,
}

impl Agreement {
    fn held(self) -> Representation {
        match self {
            Self::On(representation) => representation,
            Self::Disputed => Representation::View,
        }
    }
}

pub struct ElementAgreement {
    callers: FxHashMap<NodeId, Vec<NodeId>>,
    written_views: FxHashSet<NodeId>,
    grown: FxHashSet<NodeId>,
    given_views: FxHashSet<NodeId>,
    generic: FxHashSet<NodeId>,
}

impl ElementAgreement {
    pub fn of(classes: &SlotClasses<'_>, facts: &TextFacts<'_, '_>) -> Self {
        let passed = Self::passed_elements(classes);
        let written_views: FxHashSet<NodeId> = (passed.iter().copied())
            .filter(|class| classes.need(*class) == Some(Need::View))
            .collect();
        let mut agreement = Self {
            callers: Self::called_elements(classes, &passed)
                .chain(written_views.iter().copied())
                .map(|class| (class, Vec::new()))
                .collect(),
            written_views,
            grown: FxHashSet::default(),
            given_views: FxHashSet::default(),
            generic: FxHashSet::default(),
        };
        for (index, flow) in classes.graph().flows().iter().enumerate() {
            if classes.graph().elements().are_passed_by(index) {
                agreement.pass(flow, classes, facts);
            } else {
                agreement.store(classes.class(flow.target), facts.arriving(flow));
            }
        }
        agreement
    }

    fn called_elements(
        classes: &SlotClasses<'_>,
        passed: &FxHashSet<NodeId>,
    ) -> impl Iterator<Item = NodeId> {
        (ClassRoles::of(classes).into_iter())
            .filter(|(_, role)| *role == ClassRole::ParameterElement)
            .filter(|(class, _)| passed.contains(class))
            .map(|(class, _)| class)
    }

    fn store(&mut self, element: NodeId, arriving: ReachingText) {
        if arriving.holds(ReachingText::OWNED) {
            self.grown.insert(element);
        } else if arriving != ReachingText::NOTHING {
            self.given_views.insert(element);
        }
    }

    fn pass(&mut self, flow: &Flow, classes: &SlotClasses<'_>, facts: &TextFacts<'_, '_>) {
        let element = classes.class(flow.target);
        if let Source::Slot(node) = flow.source
            && let Some(known) = self.callers.get_mut(&element)
            && classes.class(node) != element
            && facts.knows_text_of(classes.class(node))
        {
            known.push(classes.class(node));
        }
    }

    fn passed_elements(classes: &SlotClasses<'_>) -> FxHashSet<NodeId> {
        let elements = classes.graph().elements();
        (classes.members().classes())
            .filter(|class| {
                (classes.members().nodes(*class).iter()).any(|member| elements.hold(*member))
            })
            .collect()
    }

    pub fn settle(
        &mut self,
        decided: &mut FxHashMap<NodeId, Representation>,
        readers: &GenericElements<'_, '_>,
    ) {
        let shared: Vec<(NodeId, Agreement)> = (self.callers.keys())
            .filter(|element| !self.written_views.contains(element))
            .filter(|element| !self.grown.contains(element))
            .filter_map(|element| Some((*element, self.shared(*element, decided)?)))
            .collect();
        let disputed = (shared.iter())
            .filter(|(_, agreement)| *agreement == Agreement::Disputed)
            .map(|(element, _)| *element)
            .collect();
        self.generic = readers.among(disputed);
        decided
            .extend((shared.into_iter()).map(|(element, agreement)| (element, agreement.held())));
    }

    pub fn viewed(&self, decided: &FxHashMap<NodeId, Representation>) -> FxHashSet<NodeId> {
        (self.callers.keys().copied())
            .filter(|element| decided[element] == Representation::View)
            .filter(|element| !self.generic.contains(element))
            .collect()
    }

    fn lent_to_views(&self, decided: &FxHashMap<NodeId, Representation>) -> Vec<NodeId> {
        (self.viewed(decided).iter())
            .flat_map(|element| &self.callers[element])
            .copied()
            .filter(|caller| decided[caller] == Representation::Lent)
            .collect()
    }

    pub fn unsettled(&self, decided: &FxHashMap<NodeId, Representation>) -> Vec<(NodeId, Need)> {
        let owned = (self.callers.iter())
            .filter(|(element, _)| self.grown.contains(element))
            .flat_map(|(element, callers)| callers.iter().chain([element]))
            .map(|class| (*class, Need::Owned));
        let given_views = (self.callers.keys())
            .filter(|element| self.given_views.contains(element))
            .filter(|element| decided[element] == Representation::Owned)
            .map(|class| (*class, Need::Owned));
        let viewed = (self.lent_to_views(decided).into_iter()).map(|class| (class, Need::View));
        let generic = (self.generic.iter()).map(|class| (*class, Need::Generic));
        (owned.chain(given_views))
            .chain(viewed)
            .chain(generic)
            .collect()
    }

    fn shared(
        &self,
        element: NodeId,
        decided: &FxHashMap<NodeId, Representation>,
    ) -> Option<Agreement> {
        (self.passed_to(element).iter())
            .map(|caller| match decided[caller] {
                Representation::StaticView => Representation::View,
                held => held,
            })
            .map(Agreement::On)
            .reduce(|shared, held| {
                if shared == held {
                    shared
                } else {
                    Agreement::Disputed
                }
            })
    }

    fn passed_to(&self, element: NodeId) -> FxHashSet<NodeId> {
        let mut passed = FxHashSet::default();
        let mut seen = FxHashSet::from_iter([element]);
        let mut waiting = vec![element];
        while let Some(class) = waiting.pop() {
            for caller in &self.callers[&class] {
                if !self.hands_on_what_it_is_passed(*caller) {
                    passed.insert(*caller);
                } else if seen.insert(*caller) {
                    waiting.push(*caller);
                }
            }
        }
        passed
    }

    fn hands_on_what_it_is_passed(&self, class: NodeId) -> bool {
        !self.written_views.contains(&class)
            && (self.callers.get(&class)).is_some_and(|callers| !callers.is_empty())
    }
}
