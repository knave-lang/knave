use rustc_hash::FxHashMap;

use crate::core::{BindingId, ReferenceKind};
use crate::types::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParamMode {
    Copy,
    Ref,
    Mut,
    Own,
}

impl ParamMode {
    pub fn of_reference(ty: &Type) -> Option<Self> {
        match ty {
            Type::Ref(_, _) => Some(ParamMode::Ref),
            Type::Mut(_, _) => Some(ParamMode::Mut),
            _ => None,
        }
    }

    pub fn accepts(self, kind: ReferenceKind) -> bool {
        matches!(
            (kind, self),
            (ReferenceKind::Shared, ParamMode::Ref) | (ReferenceKind::Mutable, ParamMode::Mut)
        )
    }
}

#[derive(Default)]
pub struct ParameterModes {
    modes: FxHashMap<BindingId, ParamMode>,
}

impl ParameterModes {
    pub fn new(modes: FxHashMap<BindingId, ParamMode>) -> Self {
        Self { modes }
    }

    pub fn borrows(&self, param: BindingId) -> bool {
        matches!(
            self.modes.get(&param),
            Some(ParamMode::Ref | ParamMode::Mut)
        )
    }

    pub fn mode(&self, param: BindingId) -> Option<ParamMode> {
        self.modes.get(&param).copied()
    }

    pub fn changes(&self, param: BindingId) -> bool {
        self.modes.get(&param) == Some(&ParamMode::Mut)
    }
}

#[cfg(test)]
mod tests {
    use super::ParamMode;
    use crate::core::PrimitiveType;
    use crate::types::Type;

    #[test]
    fn a_reference_type_names_the_mode_it_borrows_in() {
        let number = Type::Primitive(PrimitiveType::I64);
        assert_eq!(
            ParamMode::of_reference(&Type::shared(number.clone())),
            Some(ParamMode::Ref)
        );
        assert_eq!(
            ParamMode::of_reference(&Type::mutable(number.clone())),
            Some(ParamMode::Mut)
        );
        assert_eq!(ParamMode::of_reference(&number), None);
    }
}
