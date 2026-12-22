use rustc_hash::FxHashSet;

use crate::types::{GenericId, TemplateTies, Type, TypedProgram};

pub struct VariableTies<'p> {
    program: &'p TypedProgram,
    returned: FxHashSet<GenericId>,
}

impl<'p> VariableTies<'p> {
    pub fn of(program: &'p TypedProgram, declared: &Type, called: &Type) -> TemplateTies {
        let (Type::Function(_, parameters, result), Type::Function(_, passed, _)) =
            (declared, called)
        else {
            return TemplateTies::default();
        };
        let ties = Self {
            program,
            returned: Self::variables_in(result),
        };
        TemplateTies::holding(parameters, ties.tied_positions(parameters, passed))
    }

    fn variables_in(ty: &Type) -> FxHashSet<GenericId> {
        match ty {
            Type::Generic(variable) => FxHashSet::from_iter([*variable]),
            _ => (ty.parts().into_iter())
                .flat_map(Self::variables_in)
                .collect(),
        }
    }

    fn tied_positions(&self, parameters: &[Type], passed: &[Type]) -> Vec<usize> {
        (parameters.iter().zip(passed).enumerate())
            .filter(|(_, (parameter, passed))| {
                self.ties_every_borrow(parameter.referent(), Self::beneath(parameter, passed))
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn beneath<'t>(parameter: &Type, passed: &'t Type) -> &'t Type {
        if parameter.is_reference() {
            passed.referent()
        } else {
            passed
        }
    }

    fn ties_every_borrow(&self, parameter: &Type, passed: &Type) -> bool {
        self.program.type_holds_borrow(passed) && self.returns_every_borrow(parameter, passed)
    }

    fn returns_every_borrow(&self, parameter: &Type, passed: &Type) -> bool {
        if !self.program.type_holds_borrow(passed) {
            return true;
        }
        match (parameter, passed) {
            (Type::Generic(variable), _) => self.returned.contains(variable),
            (Type::Named(name, parts), Type::Named(_, passed_parts)) => {
                !self.program.definition_holds_borrow(*name)
                    && (parts.iter().zip(passed_parts))
                        .all(|(part, passed)| self.returns_every_borrow(part, passed))
            }
            _ => false,
        }
    }
}
