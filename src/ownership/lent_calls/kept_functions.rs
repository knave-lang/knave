use crate::types::{RustAnnotations, Type, TypedProgram};

pub struct KeptFunctions<'p> {
    annotations: RustAnnotations<'p>,
}

impl<'p> KeptFunctions<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        let rust_types = program.declarations.types().rust_types();
        Self {
            annotations: RustAnnotations::new(rust_types),
        }
    }

    pub fn have_no_room_for(closures: usize, ty: &Type) -> bool {
        let room = Self::count(ty);
        room > 0 && closures > room
    }

    pub fn are_written_in_an_annotation_of(&self, ty: &Type) -> bool {
        self.annotations.are_needed_by(ty)
    }

    pub fn are_borrowed_by(ty: &Type) -> bool {
        matches!(ty, Type::Ref(_, inner) if matches!(**inner, Type::Function(..)))
    }

    pub fn are_in_data(ty: &Type) -> bool {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::are_in_data(inner),
            Type::Named(..) => Self::count(ty) > 0,
            Type::Function(_, _, result) => Self::count(result) > 0,
            _ => false,
        }
    }

    fn count(ty: &Type) -> usize {
        match ty {
            Type::Function(..) => 1,
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::count(inner),
            Type::Named(_, arguments) => arguments.iter().map(Self::count).sum(),
            _ => 0,
        }
    }
}
