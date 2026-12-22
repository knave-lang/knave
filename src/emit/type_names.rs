use super::type_arguments::TypeArguments;
use crate::core::{Piece, PieceLiterals, PrimitiveType};
use crate::types::{Type, TypeDisplay, TypedProgram};

pub struct TypeNames<'t> {
    program: &'t TypedProgram,
    arguments: &'t TypeArguments,
}

impl<'t> TypeNames<'t> {
    pub fn new(program: &'t TypedProgram, arguments: &'t TypeArguments) -> Self {
        Self { program, arguments }
    }

    fn known_name(&self, ty: &Type) -> String {
        let projections = self.program.declarations.traits().table().projections();
        let display = TypeDisplay::new(&self.program.bindings, &self.program.generics)
            .with_projections(projections);
        format!("{:?}", display.show(ty))
    }

    fn name_at_run_time(rust: &str) -> String {
        let renamed: String = PrimitiveType::all()
            .filter(|primitive| primitive.is_integer() || primitive.is_float())
            .map(PrimitiveType::names)
            .filter(|names| names.rust() != names.shown())
            .map(|names| format!("{:?} => {:?}, ", names.rust(), names.shown()))
            .collect();
        format!("match std::any::type_name::<{rust}>() {{ {renamed}name => name }}")
    }
}

impl PieceLiterals for TypeNames<'_> {
    fn literal(&self, piece: &Piece) -> Option<String> {
        let Piece::TypeNamePlaceholder { name } = piece else {
            return None;
        };
        let (ty, rust) = self.arguments.typed(name)?;
        Some(if ty.is_concrete() {
            self.known_name(ty)
        } else {
            Self::name_at_run_time(&rust.text())
        })
    }
}
