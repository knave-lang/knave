use super::function_uses::{FunctionUses, UseKind, UseTypes};
use super::pasted_type::PastedType;
use super::shown_program::ShownProgram;
use super::ty::{GenericId, Type};
use super::type_paster::TypePaster;

pub(super) struct LiteralUses<'a> {
    entry: &'a FunctionUses,
    program: ShownProgram<'a>,
}

impl<'a> LiteralUses<'a> {
    pub(super) fn new(entry: &'a FunctionUses, program: ShownProgram<'a>) -> Self {
        Self { entry, program }
    }

    pub(super) fn shown(&self, generic: GenericId) -> Vec<PastedType> {
        self.distinct(self.known_types(generic).map(|(_, ty)| ty))
    }

    pub(super) fn concrete(&self, generic: GenericId) -> impl Iterator<Item = &'a Type> {
        self.known_types(generic)
            .map(|(_, ty)| ty)
            .filter(|ty| ty.is_concrete())
    }

    pub(super) fn shown_of_kind(&self, generic: GenericId, kind: UseKind) -> Vec<PastedType> {
        let of_kind = self
            .known_types(generic)
            .filter(|(used, _)| used.kind == kind);
        self.distinct(of_kind.map(|(_, ty)| ty))
    }

    pub(super) fn pass_as_value(&self, generic: GenericId) -> bool {
        self.known_types(generic)
            .any(|(used, _)| used.kind == UseKind::Value)
    }

    pub(super) fn pass_type_parameter(&self, generic: GenericId) -> bool {
        self.known_types(generic)
            .any(|(_, ty)| matches!(ty, Type::Generic(_)))
    }

    fn known_types(&self, generic: GenericId) -> impl Iterator<Item = (&'a UseTypes, &'a Type)> {
        let index = self.entry.index_of(generic);
        let traced =
            (self.entry.uses.iter()).filter_map(move |used| Some((used, used.traced(index?)?)));
        traced
            .flat_map(|(used, types)| types.iter().map(move |ty| (used, ty)))
            .filter(|(_, ty)| self.is_known(ty))
    }

    fn is_known(&self, ty: &Type) -> bool {
        match ty {
            Type::Generic(generic) => !self.program.typed.literal_generics.contains_key(generic),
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
    use crate::types::function_uses::{FunctionUses, UseKind, UseTypes};
    use crate::types::open_program::OpenProgram;
    use crate::types::pinning::InstantiationReport;
    use crate::types::shown_program::ShownProgram;
    use crate::types::{DefinitionGraph, GenericId, Type, TypeVar, TypedSource};

    struct UsesFixture;

    impl UsesFixture {
        fn shows_use_of(passed: impl Fn(GenericId) -> Type) -> bool {
            let source = TypedSource::expand("(defn total (x) (+ x 1))");
            let graph = DefinitionGraph::of(source.program());
            let typed = source.check(&graph);
            let literal = *(typed.literal_generics.keys().next()).expect("`x` is a literal");
            let report = InstantiationReport::of(source.program(), &graph, &typed);
            let entry = Self::used_with(literal, passed(literal));
            let program = ShownProgram {
                report: &report,
                unpinned: OpenProgram::new(&report, &typed),
                typed: &typed,
                display: &TypeDisplay::new(&typed.bindings, &typed.generics),
            };
            !LiteralUses::new(&entry, program).shown(literal).is_empty()
        }

        fn used_with(literal: GenericId, ty: Type) -> FunctionUses {
            FunctionUses {
                params: vec![literal],
                literal: vec![(literal, PrimitiveType::I64)],
                body: Type::Generic(literal),
                sites: Vec::new(),
                uses: vec![UseTypes {
                    types: vec![Some(ty)],
                    through_caller: Box::default(),
                    matched: true,
                    kind: UseKind::Call,
                }],
                written: false,
            }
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
