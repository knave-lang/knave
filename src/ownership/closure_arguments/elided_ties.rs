use crate::types::{TemplateTies, Type, TypedProgram};

pub struct ElidedTies;

impl ElidedTies {
    pub fn of(program: &TypedProgram, declared: &Type) -> TemplateTies {
        let Type::Function(_, parameters, result) = declared else {
            return TemplateTies::default();
        };
        let borrowing: Vec<usize> = (parameters.iter().enumerate())
            .filter(|(_, parameter)| program.type_holds_borrow(parameter))
            .map(|(position, _)| position)
            .collect();
        match borrowing[..] {
            [source] if program.type_holds_borrow(result) => TemplateTies::new(&[source], &[]),
            _ => TemplateTies::default(),
        }
    }
}
