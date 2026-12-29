use crate::core::ReferenceKind;
use crate::types::ClosureKind;

#[derive(Clone, Copy)]
pub(super) struct FunctionBorrow(ReferenceKind);

impl FunctionBorrow {
    pub(super) fn new(kind: ReferenceKind) -> Self {
        Self(kind)
    }

    pub(super) fn prefix(self) -> &'static str {
        match self.0 {
            ReferenceKind::Shared => "&",
            ReferenceKind::Mutable => "&mut ",
        }
    }

    pub(super) fn trait_object(self, binder: &str) -> String {
        let callable = match self.0 {
            ReferenceKind::Shared => ClosureKind::Fn,
            ReferenceKind::Mutable => ClosureKind::FnMut,
        };
        format!("{}dyn {binder}{}", self.prefix(), callable.keyword())
    }
}
