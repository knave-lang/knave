use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::ModuleId;
use crate::source::Span;

#[derive(Default)]
pub struct DefinitionReach {
    uses: Links,
    users: Links,
}

type Links = FxHashMap<ReachNode, Vec<ReachNode>>;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReachNode {
    Evaluation,
    Form(Span),
    Library(ModuleId),
    NameOf(Span),
}

impl ReachNode {
    fn form(self) -> Option<Span> {
        match self {
            Self::Form(span) => Some(span),
            Self::Evaluation | Self::Library(_) | Self::NameOf(_) => None,
        }
    }
}

impl DefinitionReach {
    pub fn forms_reaching(&self, broken: Vec<ReachNode>) -> FxHashSet<Span> {
        let reaching = Self::walk(&self.users, broken);
        reaching.into_iter().filter_map(ReachNode::form).collect()
    }

    pub fn reached_by_evaluation(&self, evaluated: &[Span]) -> FxHashSet<ReachNode> {
        let forms = evaluated.iter().copied().map(ReachNode::Form);
        self.reached_from(forms.chain([ReachNode::Evaluation]).collect())
    }

    pub(in crate::expand) fn reached_from(&self, nodes: Vec<ReachNode>) -> FxHashSet<ReachNode> {
        Self::walk(&self.uses, nodes)
    }

    pub(in crate::expand) fn add_use(&mut self, user: ReachNode, definer: ReachNode) {
        if user == definer {
            return;
        }
        let ReachNode::Form(form) = definer else {
            return self.link(user, definer);
        };
        self.link(user, ReachNode::NameOf(form));
        self.link(ReachNode::NameOf(form), definer);
    }

    pub(in crate::expand) fn attach(&mut self, attached: ReachNode, definer: Span) {
        self.link(ReachNode::NameOf(definer), attached);
    }

    fn link(&mut self, user: ReachNode, used: ReachNode) {
        self.uses.entry(user).or_default().push(used);
        self.users.entry(used).or_default().push(user);
    }

    fn walk(links: &Links, starts: Vec<ReachNode>) -> FxHashSet<ReachNode> {
        let mut seen: FxHashSet<ReachNode> = starts.iter().copied().collect();
        let mut pending = starts;
        while let Some(node) = pending.pop() {
            let linked = links.get(&node).into_iter().flatten().copied();
            pending.extend(linked.filter(|next| seen.insert(*next)));
        }
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::{DefinitionReach, ReachNode};
    use crate::core::ModuleId;
    use crate::source::{SourceId, Span};

    struct ReachFixture;

    impl ReachFixture {
        const TRAIT: usize = 0;
        const IMPL: usize = 1;
        const CALLER: usize = 2;
        const OUTER_CALLER: usize = 3;
        const UNRELATED: usize = 4;

        fn form(position: usize) -> Span {
            Span::new(SourceId::new(0), position..position + 1)
        }

        fn node(position: usize) -> ReachNode {
            ReachNode::Form(Self::form(position))
        }

        fn reached(nodes: impl IntoIterator<Item = ReachNode>) -> Vec<Span> {
            Self::sorted(nodes.into_iter().filter_map(ReachNode::form))
        }

        fn sorted(spans: impl IntoIterator<Item = Span>) -> Vec<Span> {
            let mut spans: Vec<Span> = spans.into_iter().collect();
            spans.sort_unstable();
            spans
        }

        fn forms(positions: &[usize]) -> Vec<Span> {
            positions.iter().copied().map(Self::form).collect()
        }

        fn reach() -> DefinitionReach {
            let mut reach = DefinitionReach::default();
            reach.attach(Self::node(Self::IMPL), Self::form(Self::TRAIT));
            reach.add_use(Self::node(Self::CALLER), Self::node(Self::TRAIT));
            reach.add_use(Self::node(Self::OUTER_CALLER), Self::node(Self::CALLER));
            reach.add_use(Self::node(Self::UNRELATED), Self::node(Self::UNRELATED));
            reach
        }

        fn reaching(position: usize) -> Vec<Span> {
            Self::sorted(Self::reach().forms_reaching(vec![Self::node(position)]))
        }
    }

    #[test]
    fn a_form_that_names_a_trait_reaches_each_impl_of_the_trait() {
        assert_eq!(
            ReachFixture::reaching(ReachFixture::IMPL),
            ReachFixture::forms(&[
                ReachFixture::IMPL,
                ReachFixture::CALLER,
                ReachFixture::OUTER_CALLER
            ])
        );
    }

    #[test]
    fn a_trait_does_not_reach_its_impl() {
        let reached =
            ReachFixture::reach().reached_by_evaluation(&[ReachFixture::form(ReachFixture::TRAIT)]);
        assert_eq!(
            ReachFixture::reached(reached),
            ReachFixture::forms(&[ReachFixture::TRAIT])
        );
    }

    #[test]
    fn a_form_that_names_itself_reaches_only_itself() {
        assert_eq!(
            ReachFixture::reaching(ReachFixture::UNRELATED),
            ReachFixture::forms(&[ReachFixture::UNRELATED])
        );
    }

    #[test]
    fn the_evaluated_forms_reach_through_other_definitions() {
        let mut reach = ReachFixture::reach();
        reach.add_use(
            ReachNode::Evaluation,
            ReachFixture::node(ReachFixture::OUTER_CALLER),
        );
        assert_eq!(
            ReachFixture::reached(reach.reached_by_evaluation(&[])),
            ReachFixture::forms(&[
                ReachFixture::TRAIT,
                ReachFixture::IMPL,
                ReachFixture::CALLER,
                ReachFixture::OUTER_CALLER
            ])
        );
    }

    #[test]
    fn each_form_that_imports_a_library_reaches_what_the_library_imports() {
        let [outer, inner] = [ModuleId::new(1), ModuleId::new(2)].map(ReachNode::Library);
        let mut reach = DefinitionReach::default();
        reach.add_use(ReachFixture::node(ReachFixture::CALLER), outer);
        reach.add_use(outer, inner);
        reach.add_use(ReachFixture::node(ReachFixture::OUTER_CALLER), inner);
        assert_eq!(
            ReachFixture::sorted(reach.forms_reaching(vec![inner])),
            ReachFixture::forms(&[ReachFixture::CALLER, ReachFixture::OUTER_CALLER])
        );
    }
}
