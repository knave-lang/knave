use super::node_id::NodeId;
use super::reaching_text::ReachingText;
use super::representation::Representation;
use super::slot::Slot;
use super::variable_text::VariableText;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassRole {
    NeedsOwned,
    KeepsView,
    KeepsLent,
    Lendable,
    Given,
    Stored,
    Parameter { tied: Option<NodeId> },
    ViewCandidate { tied: Option<NodeId> },
    Moved { variable: NodeId },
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
        variable_text: impl Fn(NodeId) -> VariableText,
    ) -> Representation {
        match self {
            Self::NeedsOwned => Representation::Owned,
            Self::KeepsView => Representation::View,
            Self::KeepsLent => Representation::Lent,
            Self::Parameter { tied } => {
                Self::parameter(tied, |variable| variable_text(variable).reaching)
            }
            Self::Moved { variable } => Self::moved(variable_text(variable).reaching),
            Self::ViewCandidate { tied } => {
                Self::parameter(tied, |variable| variable_text(variable).moved_onward)
            }
            Self::Lendable
            | Self::Given
            | Self::Stored
            | Self::Local
            | Self::ParameterElement
            | Self::Held
            | Self::Passing => self.of_reaching(reaching),
        }
    }

    fn of_reaching(self, reaching: ReachingText) -> Representation {
        match self {
            Self::Lendable => Self::lendable(reaching),
            Self::Stored => Representation::of_stored(reaching),
            Self::Given | Self::Local | Self::Passing => Representation::of_local(reaching),
            Self::ParameterElement | Self::Held => Representation::of_held(reaching),
            Self::NeedsOwned
            | Self::KeepsView
            | Self::KeepsLent
            | Self::Parameter { .. }
            | Self::Moved { .. }
            | Self::ViewCandidate { .. } => {
                unreachable!("`decide` settles a role that reaching text does not decide")
            }
        }
    }

    fn lendable(reaching: ReachingText) -> Representation {
        if reaching.holds(ReachingText::OWNED) {
            Representation::Owned
        } else {
            Representation::Lent
        }
    }

    fn moved(variable: ReachingText) -> Representation {
        if variable.holds(ReachingText::OWNED) {
            Representation::Owned
        } else {
            Representation::View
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

    pub fn stands_without_text(self) -> bool {
        !matches!(
            self,
            Self::Given
                | Self::Local
                | Self::Held
                | Self::Passing
                | Self::ParameterElement
                | Self::Lendable
        )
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
    use super::{ClassRole, ReachingText, Representation, VariableText};
    use crate::ownership::text::node_id::NodeId;

    struct Reaching;

    impl Reaching {
        fn nothing(_: NodeId) -> VariableText {
            VariableText::default()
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
