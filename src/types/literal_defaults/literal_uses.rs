use crate::types::display::TypeDisplay;
use crate::types::function_uses::{FunctionUses, UseKind};
use crate::types::pasted_type::PastedType;
use crate::types::ty::{GenericId, Type};
use crate::types::type_paster::TypePaster;
use crate::types::typed::TypedProgram;

pub(super) struct LiteralUses<'a> {
    entry: &'a FunctionUses,
    typed: &'a TypedProgram,
    display: &'a TypeDisplay<'a>,
}

impl<'a> LiteralUses<'a> {
    pub(super) fn new(
        entry: &'a FunctionUses,
        typed: &'a TypedProgram,
        display: &'a TypeDisplay<'a>,
    ) -> Self {
        Self {
            entry,
            typed,
            display,
        }
    }

    pub(super) fn disagree(&self, generic: GenericId) -> bool {
        self.shown(generic).len() >= 2
    }

    pub(super) fn shown(&self, generic: GenericId) -> Vec<PastedType> {
        self.distinct(self.known_types(generic).map(|(_, ty)| ty))
    }

    pub(super) fn shown_of_kind(&self, generic: GenericId, kind: UseKind) -> Vec<PastedType> {
        let of_kind = (self.known_types(generic)).filter(|(used_as, _)| *used_as == kind);
        self.distinct(of_kind.map(|(_, ty)| ty))
    }

    fn known_types(&self, generic: GenericId) -> impl Iterator<Item = (UseKind, &'a Type)> {
        let traced = (self.entry.uses_of(generic))
            .filter_map(move |(kind, used)| Some((kind, used.traced(generic)?)));
        traced
            .flat_map(|(kind, types)| types.iter().map(move |ty| (kind, ty)))
            .filter(|(_, ty)| self.is_known(ty))
    }

    fn is_known(&self, ty: &Type) -> bool {
        match ty {
            Type::Generic(generic) => !self.typed.generic_origins.literals().contains_key(generic),
            _ => ty.is_concrete(),
        }
    }

    fn distinct<'t>(&self, types: impl Iterator<Item = &'t Type>) -> Vec<PastedType> {
        let mut distinct = Vec::new();
        for ty in types {
            let shown = TypePaster::paste(self.display, ty);
            if !distinct.contains(&shown) {
                distinct.push(shown);
            }
        }
        distinct
    }
}

#[cfg(test)]
mod tests {
    use super::LiteralUses;
    use crate::core::PrimitiveType;
    use crate::types::display::TypeDisplay;
    use crate::types::function_uses::FunctionUsesFixture;
    use crate::types::{GenericId, Type, TypeVar};

    struct UsesFixture;

    impl UsesFixture {
        fn shows_use_of(passed: impl Fn(GenericId) -> Type) -> bool {
            let fixture = FunctionUsesFixture::new();
            let literal = fixture.literal();
            let entry = fixture.called_with(passed(literal));
            let typed = fixture.typed();
            let display = TypeDisplay::new(&typed.bindings, &typed.generics);
            !(LiteralUses::new(&entry, typed, &display).shown(literal)).is_empty()
        }

        fn uses_disagree(passed: impl IntoIterator<Item = PrimitiveType>) -> bool {
            let fixture = FunctionUsesFixture::new();
            let entry = fixture.called_with_each(passed.into_iter().map(Type::Primitive));
            let typed = fixture.typed();
            let display = TypeDisplay::new(&typed.bindings, &typed.generics);
            LiteralUses::new(&entry, typed, &display).disagree(fixture.literal())
        }
    }

    #[test]
    fn a_decided_type_is_shown() {
        assert!(UsesFixture::shows_use_of(|_| Type::Primitive(
            PrimitiveType::U8
        )));
    }

    #[test]
    fn an_undecided_literal_is_not_shown() {
        assert!(!UsesFixture::shows_use_of(Type::Generic));
    }

    #[test]
    fn a_type_that_holds_an_undecided_type_is_not_shown() {
        assert!(!UsesFixture::shows_use_of(|_| Type::shared(Type::Var(
            TypeVar::new(0)
        ))));
    }

    #[test]
    fn uses_of_one_type_do_not_disagree() {
        assert!(!UsesFixture::uses_disagree([
            PrimitiveType::U8,
            PrimitiveType::U8
        ]));
    }

    #[test]
    fn uses_of_two_types_disagree() {
        assert!(UsesFixture::uses_disagree([
            PrimitiveType::U8,
            PrimitiveType::I64
        ]));
    }
}
