use super::Template;
use crate::core::{Piece, PrimitiveType};
use crate::emit::fragment::{Code, Precedence};
use crate::emit::type_arguments::TypeArguments;
use crate::types::{Type, TypeDisplay, TypedProgram};

pub struct TypeNames<'p> {
    program: &'p TypedProgram,
}

impl<'p> TypeNames<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn fill(&self, types: TypeArguments, template: &Template) -> TypeArguments {
        template
            .parsed
            .pieces()
            .iter()
            .fold(types, |types, piece| match piece {
                Piece::TypeNamePlaceholder { name } => {
                    types.with_shown(name, |ty, rust| self.shown(ty, rust))
                }
                _ => types,
            })
    }

    fn shown(&self, ty: &Type, rust: &Code) -> Code {
        match ty {
            Type::Generic(_) => Self::name_at_run_time(&rust.text()),
            _ => self.written_name(ty),
        }
    }

    fn written_name(&self, ty: &Type) -> Code {
        let projections = self.program.declarations.traits().table().projections();
        let display = TypeDisplay::new(&self.program.bindings, &self.program.generics)
            .with_projections(projections);
        Code::atom(format!("{:?}", display.show(ty)))
    }

    fn name_at_run_time(rust: &str) -> Code {
        let renamed: String = PrimitiveType::all()
            .filter(|primitive| primitive.is_integer() || primitive.is_float())
            .map(PrimitiveType::names)
            .filter(|names| names.rust() != names.shown())
            .map(|names| format!("{:?} => {:?}, ", names.rust(), names.shown()))
            .collect();
        let named = format!("match std::any::type_name::<{rust}>() {{ {renamed}name => name }}");
        Code::joined(vec![Code::atom(named)], Precedence::Operator)
    }
}
