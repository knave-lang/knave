use super::node_id::NodeId;
use super::reaching_text::ReachingText;
use super::representation::Representation;
use super::slot::Slot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassRole {
    NeedsOwned,
    KeepsView,
    KeepsLent,
    Lendable,
    Stored,
    Parameter { tied: Option<NodeId> },
    Local,
    ParameterElement,
    Held,
    Passing,
}

impl ClassRole {
    pub fn unseen(slot: &Slot) -> Self {
        if slot.is_stored_place() {
            Self::Stored
        } else {
            Self::Held
        }
    }

    pub fn decide(
        self,
        reaching: ReachingText,
        reaching_at: impl Fn(NodeId) -> ReachingText,
    ) -> Representation {
        if let Some(pinned) = self.pinned() {
            return pinned;
        }
        match self {
            Self::Lendable => Self::lendable(reaching),
            Self::Stored => Representation::of_stored(reaching),
            Self::Parameter { tied } => Self::parameter(tied, reaching_at),
            Self::Local => Representation::of_local(reaching),
            _ => Representation::of_held(reaching),
        }
    }

    fn pinned(self) -> Option<Representation> {
        match self {
            Self::NeedsOwned => Some(Representation::Owned),
            Self::KeepsView => Some(Representation::View),
            Self::KeepsLent => Some(Representation::Lent),
            _ => None,
        }
    }

    fn lendable(reaching: ReachingText) -> Representation {
        if reaching.holds(ReachingText::OWNED) {
            Representation::Owned
        } else {
            Representation::Lent
        }
    }

    fn parameter(
        tied: Option<NodeId>,
        reaching_at: impl Fn(NodeId) -> ReachingText,
    ) -> Representation {
        tied.map_or(Representation::View, |variable| {
            Representation::of_tied_parameter(reaching_at(variable))
        })
    }

    pub fn hands_on_its_decision(self) -> bool {
        matches!(
            self,
            Self::KeepsView | Self::Local | Self::ParameterElement | Self::Held
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{ClassRole, ReachingText, Representation};
    use crate::ownership::text::node_id::NodeId;

    struct Reaching;

    impl Reaching {
        fn nothing(_: NodeId) -> ReachingText {
            ReachingText::NOTHING
        }
    }

    #[test]
    fn lendable_text_is_owned_once_owned_text_reaches_it() {
        let owned = ClassRole::Lendable.decide(ReachingText::OWNED, Reaching::nothing);
        let lent = ClassRole::Lendable.decide(ReachingText::NOTHING, Reaching::nothing);
        assert_eq!(owned, Representation::Owned);
        assert_eq!(lent, Representation::Lent);
    }
}
