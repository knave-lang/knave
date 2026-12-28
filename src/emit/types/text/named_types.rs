use super::type_spelling::TypeSpelling;
use crate::core::{BindingId, Piece};
use crate::emit::types::lifetimes::TypePlace;
use crate::emit::types::type_paths::TypePaths;
use crate::ownership::OpaqueBorrows;
use crate::types::{Lifetime, RustType, Type, TypedProgram};

pub(in crate::emit::types) struct NamedTypes<'t> {
    program: &'t TypedProgram,
    paths: TypePaths<'t>,
    types: &'t dyn TypeSpelling,
}

impl<'t> NamedTypes<'t> {
    pub(in crate::emit::types) const INFERRED: &'static str = "_";
    const ELIDED_LIFETIME_ARGUMENT: &'static str = "'_";

    pub(in crate::emit::types) fn new(
        program: &'t TypedProgram,
        paths: TypePaths<'t>,
        types: &'t dyn TypeSpelling,
    ) -> Self {
        Self {
            program,
            paths,
            types,
        }
    }

    pub(in crate::emit::types) fn show(
        &self,
        binding: BindingId,
        arguments: &[Type],
        place: &TypePlace,
    ) -> String {
        match self.program.declarations.types().rust_types().get(binding) {
            Some(rust_type) => self.rust_type(rust_type, arguments, place),
            None => self.declared(binding, arguments, place),
        }
    }

    fn declared(&self, binding: BindingId, arguments: &[Type], place: &TypePlace) -> String {
        let lifetime = place
            .lifetime_name(Lifetime::Elided, self.program)
            .unwrap_or_else(|| Self::ELIDED_LIFETIME_ARGUMENT.to_string());
        let mut shown = vec![lifetime; self.lifetime_parameter_count(binding)];
        let inner = place.inner();
        shown.extend((arguments.iter()).map(|argument| self.types.show_at(argument, &inner)));
        Self::applied(self.paths.of_type(binding), &shown)
    }

    fn lifetime_parameter_count(&self, binding: BindingId) -> usize {
        let types = self.program.declarations.types();
        let lifetimes = types
            .structs()
            .get(binding)
            .map(|definition| &definition.lifetimes)
            .or_else(|| {
                types
                    .enums()
                    .get(binding)
                    .map(|definition| &definition.lifetimes)
            });
        lifetimes.map_or(0, |lifetimes| {
            if lifetimes.is_empty() {
                usize::from(self.program.definition_holds_borrow(binding))
            } else {
                lifetimes.len()
            }
        })
    }

    fn applied(path: String, arguments: &[String]) -> String {
        if arguments.is_empty() {
            return path;
        }
        format!("{path}<{}>", arguments.join(", "))
    }

    fn rust_type(&self, rust_type: &RustType, arguments: &[Type], place: &TypePlace) -> String {
        let inside = if rust_type.is_opaque() {
            place.inside_opaque_type(|| self.hold_elided_borrow(arguments))
        } else {
            Some(place.inner())
        };
        let Some(inside) = inside else {
            return Self::INFERRED.to_string();
        };
        let template = rust_type.template_for(arguments.first());
        template
            .pieces()
            .iter()
            .map(|piece| match piece {
                Piece::Literal(text) => text.to_string(),
                Piece::Placeholder { index, .. } => self.types.show_at(&arguments[*index], &inside),
                Piece::TypePlaceholder { .. }
                | Piece::TypeNamePlaceholder { .. }
                | Piece::BinderPlaceholder { .. }
                | Piece::FormatPlaceholder { .. } => Self::INFERRED.to_string(),
            })
            .collect()
    }

    fn hold_elided_borrow(&self, arguments: &[Type]) -> bool {
        let borrows = OpaqueBorrows::new(self.program);
        (arguments.iter()).any(|argument| borrows.holds_elided_borrow(argument))
    }
}
