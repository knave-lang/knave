use super::attachment::Attachment;
use crate::core::{BindingArena, BindingId, BindingKind, ModuleId};

pub(super) struct OutsideImpl<'t> {
    pub(super) bindings: &'t BindingArena,
    pub(super) module: ModuleId,
}

impl OutsideImpl<'_> {
    const TRAIT_AND_IMPLEMENTOR: usize = 2;

    pub(super) fn may_be_given_by(&self, attachment: &Attachment) -> bool {
        match attachment {
            Attachment::Named(_) => false,
            Attachment::Impl(parts) => self.may_be_stated_by(parts),
            Attachment::TypeRow(types) => !self.has_own(types),
            Attachment::FailedCall(types) => self.has_imported(types),
        }
    }

    pub(super) fn is_of_no_known_type(&self, attachment: &Attachment) -> bool {
        match attachment {
            Attachment::Named(_) | Attachment::FailedCall(_) => false,
            Attachment::Impl(_) | Attachment::TypeRow(_) => {
                let subjects = attachment.subjects();
                !subjects.into_iter().any(|subject| self.is_type(subject))
            }
        }
    }

    pub(super) fn is_own_type(&self, name: BindingId) -> bool {
        self.is_own(name) && self.is_type(name)
    }

    fn is_type(&self, name: BindingId) -> bool {
        matches!(
            self.bindings.get(name).kind(),
            BindingKind::Struct(_)
                | BindingKind::Enum(_)
                | BindingKind::RustType(_)
                | BindingKind::KernelType(_)
        )
    }

    fn may_be_stated_by(&self, parts: &[Vec<BindingId>]) -> bool {
        let outside = parts.iter().filter(|part| !self.has_own(part)).count();
        outside == parts.len() || outside >= Self::TRAIT_AND_IMPLEMENTOR
    }

    fn has_own(&self, names: &[BindingId]) -> bool {
        names.iter().any(|name| self.is_own(*name))
    }

    fn has_imported(&self, names: &[BindingId]) -> bool {
        let mut names = names.iter();
        names.any(|name| !self.is_own(*name) && !self.bindings.is_saved(*name))
    }

    fn is_own(&self, name: BindingId) -> bool {
        self.bindings.get(name).kind().defining_module() == Some(self.module)
    }
}
