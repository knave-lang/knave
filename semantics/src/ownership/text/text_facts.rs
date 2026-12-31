use rustc_hash::{FxHashMap, FxHashSet};

use super::call_results::CallResults;
use super::class_role::ClassRole;
use super::flow::Flow;
use super::need::Need;
use super::node_id::NodeId;
use super::reaching_text::ReachingText;
use super::representation::Representation;
use super::slot_classes::SlotClasses;
use super::slot_classes::class_roles::ClassRoles;
use super::source::Source;
use super::transfer::Transfer;
use super::variable_text::VariableText;
use crate::core::BindingId;

pub struct TextFacts<'c, 'g> {
    classes: &'c SlotClasses<'g>,
    calls: &'c CallResults,
    views: FxHashSet<NodeId>,
    unreached_owners: FxHashSet<NodeId>,
    reaching: FxHashMap<NodeId, ReachingText>,
    moved: FxHashMap<NodeId, ReachingText>,
}

impl<'c, 'g> TextFacts<'c, 'g> {
    pub fn spread(classes: &'c SlotClasses<'g>, calls: &'c CallResults) -> Self {
        let roles = ClassRoles::of(classes);
        let mut facts = Self::spread_handing_views((classes, calls), FxHashSet::default());
        loop {
            let views = facts.view_classes(&roles);
            if views.len() == facts.views.len() {
                return facts;
            }
            facts = Self::spread_handing_views((classes, calls), views);
        }
    }

    pub fn at(&self, class: NodeId) -> ReachingText {
        self.reaching.get(&class).copied().unwrap_or_default()
    }

    pub fn knows_text_of(&self, class: NodeId) -> bool {
        self.handed_on(class) != ReachingText::NOTHING
    }

    pub fn variable_text(&self, variable: NodeId) -> VariableText {
        VariableText {
            reaching: self.at(variable),
            moved_onward: (self.variables_onward(variable).into_iter())
                .filter_map(|onward| self.moved.get(&onward).copied())
                .fold(ReachingText::NOTHING, ReachingText::with),
        }
    }

    fn variables_onward(&self, variable: NodeId) -> FxHashSet<NodeId> {
        let mut reached = FxHashSet::from_iter([variable]);
        let mut waiting = vec![variable];
        while let Some(class) = waiting.pop() {
            for flow in self.classes.graph().flows() {
                if let Source::Slot(source) = flow.source
                    && self.classes.class(source) == class
                    && reached.insert(self.classes.class(flow.target))
                {
                    waiting.push(self.classes.class(flow.target));
                }
            }
        }
        reached.retain(|class| self.classes.is_variable(*class));
        reached
    }

    pub fn brings_short_lived_text(&self, flow: &Flow) -> bool {
        self.arriving(flow).is_short_lived()
    }

    pub fn lends_anew(&self, flow: &Flow) -> bool {
        let lasting = self.emitted(flow).without(ReachingText::SHORT_LIVED);
        self.transfer(flow).carry(lasting).is_short_lived()
    }

    pub fn arriving(&self, flow: &Flow) -> ReachingText {
        if let Transfer::Through(parameter) = flow.transfer
            && !self.passes_through(parameter, flow.target)
        {
            return ReachingText::NOTHING;
        }
        self.transfer(flow).carry(self.emitted(flow))
    }

    fn spread_handing_views(
        (classes, calls): (&'c SlotClasses<'g>, &'c CallResults),
        views: FxHashSet<NodeId>,
    ) -> Self {
        let mut facts = Self {
            classes,
            calls,
            views,
            unreached_owners: FxHashSet::default(),
            reaching: FxHashMap::default(),
            moved: FxHashMap::default(),
        };
        while facts.spread_once() {}
        facts.unreached_owners = facts.owners_without_text();
        while facts.spread_once() {}
        facts
    }

    fn owners_without_text(&self) -> FxHashSet<NodeId> {
        (self.classes.members().needing(Need::Owned).into_iter())
            .filter(|class| self.at(*class) == ReachingText::NOTHING)
            .collect()
    }

    fn view_classes(&self, roles: &[(NodeId, ClassRole)]) -> FxHashSet<NodeId> {
        (roles.iter())
            .filter(|(class, role)| self.hands_on_a_view(*class, *role))
            .map(|(class, _)| *class)
            .chain(self.views.iter().copied())
            .collect()
    }

    fn hands_on_a_view(&self, class: NodeId, role: ClassRole) -> bool {
        let decided = role.decide(self.at(class), |tied| self.variable_text(tied));
        role.hands_on_its_decision()
            && matches!(decided, Representation::View | Representation::StaticView)
    }

    fn spread_once(&mut self) -> bool {
        let mut changed = false;
        for flow in self.classes.graph().flows() {
            let target = self.classes.class(flow.target);
            let arriving = self.arriving(flow);
            changed |= Self::gather(&mut self.reaching, target, arriving);
            if !self.transfer(flow).lends() {
                changed |= Self::gather(&mut self.moved, target, arriving);
            }
        }
        changed
    }

    fn gather(
        texts: &mut FxHashMap<NodeId, ReachingText>,
        class: NodeId,
        arriving: ReachingText,
    ) -> bool {
        let before = texts.get(&class).copied().unwrap_or_default();
        let after = before.with(arriving);
        let changed = after != before;
        if changed {
            texts.insert(class, after);
        }
        changed
    }

    fn emitted(&self, flow: &Flow) -> ReachingText {
        match flow.source {
            Source::Text(text) => text,
            Source::Slot(node) if self.classes.parameters().is_lent(node) => ReachingText::LENT,
            Source::Slot(node) if self.speaks_for_itself(node, flow.target) => {
                ReachingText::PARAMETER
            }
            Source::Slot(node) if self.classes.members().view_a_field_at(node) => {
                ReachingText::BORROWED
            }
            Source::Slot(node) => {
                let class = self.classes.class(node);
                let text = self.handed_on(class);
                if self.reads_a_view_result(class, flow.target) {
                    text.without(ReachingText::PARAMETER)
                } else {
                    text
                }
            }
        }
    }

    fn handed_on(&self, class: NodeId) -> ReachingText {
        let text = self.at(class);
        if self.views.contains(&class) {
            Transfer::View.carry(text)
        } else if self.unreached_owners.contains(&class) {
            ReachingText::OWNED
        } else if text.holds(ReachingText::LENT) && self.classes.need(class) == Some(Need::Lent) {
            ReachingText::LENT
        } else {
            text
        }
    }

    fn transfer(&self, flow: &Flow) -> Transfer {
        match flow.source {
            Source::Slot(node)
                if self.classes.parameters().is_read_only(node)
                    && self.classes.need(self.classes.class(node)) != Some(Need::Lent) =>
            {
                flow.transfer.without_referent()
            }
            _ => flow.transfer,
        }
    }

    fn reads_a_view_result(&self, class: NodeId, per_call: NodeId) -> bool {
        self.calls.result_of(self.classes.class(per_call)) == Some(class)
            && self.views.contains(&class)
    }

    fn passes_through(&self, parameter: BindingId, per_call: NodeId) -> bool {
        self.calls
            .result_of(self.classes.class(per_call))
            .is_some_and(|result| {
                self.views.contains(&result) && self.calls.reaches(result, parameter)
            })
    }

    fn speaks_for_itself(&self, node: NodeId, target: NodeId) -> bool {
        self.classes.parameters().is_read_only(node)
            && !self.classes.is_variable(self.classes.class(target))
    }
}
