use crate::emit::unnamed_type::UnnamedType;
use crate::types::{OpaqueTypes, Type, TypedProgram};

pub(super) struct SharedAnnotations<'a> {
    program: &'a TypedProgram,
}

impl<'a> SharedAnnotations<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn can_annotate(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        !OpaqueTypes::new(rust_types).occur_in(ty) && self.can_name_functions_of(ty)
    }

    fn can_name_functions_of(&self, ty: &Type) -> bool {
        match ty {
            Type::Function(_, parameters, result) => {
                !result.holds_function() && !(parameters.iter()).any(|part| self.is_borrowing(part))
            }
            _ => (ty.parts().into_iter()).all(|part| self.can_name_functions_of(part)),
        }
    }

    fn is_borrowing(&self, parameter: &Type) -> bool {
        parameter.holds_function() || self.program.type_holds_borrow(parameter)
    }

    pub(super) fn annotation_of(&self, ty: &Type) -> Type {
        match ty {
            Type::Function(kind, parameters, result) if self.program.type_holds_borrow(result) => {
                Type::Function(
                    *kind,
                    parameters.clone(),
                    Box::new(UnnamedType::placeholder()),
                )
            }
            Type::Function(..) => ty.clone(),
            _ => ty.map_parts(|part| self.annotation_of(part)),
        }
    }
}
