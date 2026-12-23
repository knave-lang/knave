use super::shown_program::ShownProgram;
use crate::types::function_uses::FunctionUses;
use crate::types::pasted_type::PastedType;
use crate::types::ty::{GenericId, Type};
use crate::types::type_paster::TypePaster;
use crate::types::use_kind::UseKind;

pub(in crate::types) struct LiteralUses<'a> {
    entry: &'a FunctionUses,
    program: ShownProgram<'a>,
}

impl<'a> LiteralUses<'a> {
    pub(in crate::types) fn new(entry: &'a FunctionUses, program: ShownProgram<'a>) -> Self {
        Self { entry, program }
    }

    pub(in crate::types) fn disagree(&self, generic: GenericId) -> bool {
        self.shown(generic).len() >= 2
    }

    pub(in crate::types) fn shown(&self, generic: GenericId) -> Vec<PastedType> {
        self.distinct(self.known_types(generic).map(|(_, ty)| ty))
    }

    pub(in crate::types) fn concrete(&self, generic: GenericId) -> impl Iterator<Item = &'a Type> {
        self.known_types(generic)
            .map(|(_, ty)| ty)
            .filter(|ty| ty.is_concrete())
    }

    pub(in crate::types) fn shown_of_kind(
        &self,
        generic: GenericId,
        kind: UseKind,
    ) -> Vec<PastedType> {
        let of_kind = (self.known_types(generic)).filter(|(used_as, _)| *used_as == kind);
        self.distinct(of_kind.map(|(_, ty)| ty))
    }

    pub(in crate::types) fn pass_as_value(&self, generic: GenericId) -> bool {
        self.known_types(generic)
            .any(|(used_as, _)| used_as == UseKind::Value)
    }

    pub(in crate::types) fn pass_type_parameter(&self, generic: GenericId) -> bool {
        self.known_types(generic)
            .any(|(_, ty)| matches!(ty, Type::Generic(_)))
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
            Type::Generic(generic) => !self.program.latest.is_open_literal(*generic),
            _ => ty.is_concrete(),
        }
    }

    fn distinct<'t>(&self, types: impl Iterator<Item = &'t Type>) -> Vec<PastedType> {
        let mut distinct = Vec::new();
        for ty in types {
            let shown = TypePaster::paste(self.program.display, ty);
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
    use crate::types::function_uses_fixture::FunctionUsesFixture;
    use crate::types::signature_suggestions::LazyLiteralFlow;
    use crate::types::signature_suggestions::RefusedSignatures;
    use crate::types::signature_suggestions::ShownProgram;
    use crate::types::{GenericId, Type, TypeVar};

    struct UsesFixture;

    impl UsesFixture {
        fn shows_use_of(passed: impl Fn(GenericId) -> Type) -> bool {
            let fixture = FunctionUsesFixture::new();
            let literal = fixture.literal();
            let entry = fixture.called_with(passed(literal));
            let open = fixture.open_program();
            let program = ShownProgram {
                latest: open,
                unpinned: open,
                unpinned_flow: &LazyLiteralFlow::new(open),
                display: &TypeDisplay::new(&open.typed().bindings, &open.typed().generics),
                refused: &RefusedSignatures::default(),
            };
            !LiteralUses::new(&entry, program).shown(literal).is_empty()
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
}
