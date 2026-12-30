use crate::emit::unnamed_type::UnnamedType;
use crate::types::{OpaqueTypes, Type, TypedProgram};

pub(in crate::emit) struct SharedAnnotations<'a> {
    program: &'a TypedProgram,
}

impl<'a> SharedAnnotations<'a> {
    pub(in crate::emit) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(in crate::emit) fn can_annotate(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        !OpaqueTypes::new(rust_types).occur_in(ty) && self.can_name_functions_of(ty)
    }

    fn can_name_functions_of(&self, ty: &Type) -> bool {
        match ty {
            Type::Function(_, parameters, result) => {
                let returns_a_function = result.holds_function();
                let takes_a_function = parameters.iter().any(Type::holds_function);
                let takes_a_borrow =
                    (parameters.iter()).any(|parameter| self.program.type_holds_borrow(parameter));
                !(returns_a_function || takes_a_function || takes_a_borrow)
            }
            _ => (ty.parts().into_iter()).all(|part| self.can_name_functions_of(part)),
        }
    }

    pub(in crate::emit) fn annotation_of(&self, ty: &Type) -> Type {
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
