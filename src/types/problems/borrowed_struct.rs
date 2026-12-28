use crate::core::ReferenceKind;

pub(in crate::types) struct BorrowedStruct {
    name: String,
    shown: String,
    access: ReferenceKind,
}

impl BorrowedStruct {
    pub(in crate::types) fn new(name: String, shown: String, access: ReferenceKind) -> Self {
        Self {
            name,
            shown,
            access,
        }
    }

    pub(in crate::types) fn name(&self) -> &str {
        &self.name
    }

    pub(in crate::types) fn shown(&self) -> &str {
        &self.shown
    }

    pub(in crate::types) fn access(&self) -> ReferenceKind {
        self.access
    }
}
