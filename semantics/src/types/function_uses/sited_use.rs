use super::struct_passage::StructPassage;
use super::use_kind::UseKind;
use crate::core::BindingId;
use crate::scope::Scope;
use crate::source::Span;
use crate::types::ty::Type;

pub struct SitedUse {
    pub enclosing: BindingId,
    pub span: Span,
    pub passing_expansion: Option<Scope>,
    pub kind: UseKind,
    pub passed: Option<Type>,
}

impl SitedUse {
    pub(in crate::types) fn passage(&self) -> StructPassage {
        StructPassage {
            enclosing: self.enclosing,
            call: self.span,
            passing_expansion: self.passing_expansion,
        }
    }
}
