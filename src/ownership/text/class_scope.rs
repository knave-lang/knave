use rustc_hash::FxHashSet;

use super::node_id::NodeId;

pub enum ClassScope {
    Whole,
    Within(FxHashSet<NodeId>),
}

impl ClassScope {
    pub fn holds(&self, class: NodeId) -> bool {
        match self {
            Self::Whole => true,
            Self::Within(classes) => classes.contains(&class),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ClassScope, NodeId};

    #[test]
    fn the_whole_scope_holds_every_class_and_a_narrow_one_only_its_own() {
        let within = ClassScope::Within([NodeId(1)].into_iter().collect());
        assert!(ClassScope::Whole.holds(NodeId(2)));
        assert!(within.holds(NodeId(1)));
        assert!(!within.holds(NodeId(2)));
    }
}
