use rustc_hash::FxHashMap;

use crate::ownership::text::class_role::ClassRole;
use crate::ownership::text::need::Need;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_classes::SlotClasses;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::source::Source;

pub struct ClassRoles<'c, 'g> {
    classes: &'c SlotClasses<'g>,
    tied: FxHashMap<NodeId, NodeId>,
}

impl<'c, 'g> ClassRoles<'c, 'g> {
    pub fn of(classes: &'c SlotClasses<'g>) -> Vec<(NodeId, ClassRole)> {
        let roles = Self {
            classes,
            tied: Self::tied_variables(classes),
        };
        (classes.members().classes())
            .map(|class| (class, roles.role(class)))
            .collect()
    }

    fn tied_variables(classes: &SlotClasses<'_>) -> FxHashMap<NodeId, NodeId> {
        (classes.graph().flows().iter())
            .filter_map(|flow| match flow.source {
                Source::Slot(node) if classes.parameters().is_read_only(node) => {
                    Some((classes.class(node), classes.class(flow.target)))
                }
                _ => None,
            })
            .filter(|(_, target)| classes.is_variable(*target))
            .collect()
    }

    fn role(&self, class: NodeId) -> ClassRole {
        let members: Vec<&Slot> = self.classes.members().slots(class).collect();
        match self.pinned_need(class, &members) {
            Some(Need::Owned) => ClassRole::NeedsOwned,
            Some(Need::View | Need::Generic) => ClassRole::KeepsView,
            Some(Need::Lent) => ClassRole::KeepsLent,
            Some(Need::Lendable) if Self::hold_a_parameter(&members) => ClassRole::KeepsLent,
            Some(Need::Lendable) => ClassRole::Lendable,
            Some(Need::Given) => Self::given_role(&members),
            _ => self.unpinned_role(class, &members),
        }
    }

    fn given_role(members: &[&Slot]) -> ClassRole {
        if Self::hold_a_stored_place(members) {
            ClassRole::Stored
        } else if Self::are_parameter_elements(members) {
            ClassRole::ParameterElement
        } else {
            ClassRole::Given
        }
    }

    fn pinned_need(&self, class: NodeId, members: &[&Slot]) -> Option<Need> {
        let follows_its_flows =
            self.classes.parameters().follow_their_flows() && Self::hold_a_parameter(members);
        (self.classes.need(class)).filter(|need| *need != Need::View || !follows_its_flows)
    }

    fn unpinned_role(&self, class: NodeId, members: &[&Slot]) -> ClassRole {
        if Self::hold_a_stored_place(members) {
            return ClassRole::Stored;
        }
        let parameters = self.classes.parameters();
        match parameters.role(class, members) {
            Some(role) => role,
            None if Self::hold_a_parameter(members) => {
                parameters.tied_role(members, self.tied.get(&class).copied())
            }
            None => Self::inner_role(members),
        }
    }

    fn inner_role(members: &[&Slot]) -> ClassRole {
        if members.iter().all(|slot| Self::is_local(slot)) {
            ClassRole::Local
        } else if Self::are_parameter_elements(members) {
            ClassRole::ParameterElement
        } else if members.iter().any(|slot| slot.owner().is_decided()) {
            ClassRole::Held
        } else {
            ClassRole::Passing
        }
    }

    fn is_local(slot: &Slot) -> bool {
        matches!(slot.owner(), SlotOwner::Local(_)) && slot.is_whole()
    }

    fn hold_a_stored_place(members: &[&Slot]) -> bool {
        members.iter().any(|slot| slot.is_stored_place())
    }

    fn hold_a_parameter(members: &[&Slot]) -> bool {
        members.iter().any(|slot| slot.parameter().is_some())
    }

    fn are_parameter_elements(members: &[&Slot]) -> bool {
        let mut decided = (members.iter())
            .filter(|slot| slot.owner().is_decided())
            .peekable();
        decided.peek().is_some()
            && decided.all(|slot| {
                matches!(slot.owner(), SlotOwner::Parameter(_)) && slot.parameter().is_none()
            })
    }
}
