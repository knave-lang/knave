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
