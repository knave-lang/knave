use super::declarations::{DeclaredTypes, TypeDeclarations};
use super::ty::Type;
use super::typed::{Borrow, TypedArgument};

pub struct PassedReference<'t> {
    pub parameter: &'t Type,
    pub passed: &'t Type,
    pub referent: &'t Type,
}

pub struct HeldViewBorrow<'a> {
    declared: DeclaredTypes<'a>,
}

impl<'a> HeldViewBorrow<'a> {
    pub fn new(declarations: &'a TypeDeclarations) -> Self {
        Self {
            declared: DeclaredTypes::new(declarations),
        }
    }

    pub fn passed_reference<'t>(
        parameter: &'t Type,
        argument: &'t TypedArgument,
    ) -> Option<PassedReference<'t>> {
        let Type::Ref(_, parameter_referent) = parameter else {
            return None;
        };
        let passed = &argument.value.ty;
        let Type::Ref(_, referent) = passed else {
            return None;
        };
        let to_generic =
            argument.borrow == Borrow::None && matches!(**parameter_referent, Type::Generic(_));
        (to_generic || argument.passes_reference_as_is(parameter)).then_some(PassedReference {
            parameter: parameter_referent,
            passed,
            referent,
        })
    }

    pub fn passed_view<'t>(
        &self,
        parameter: &'t Type,
        argument: &'t TypedArgument,
    ) -> Option<PassedReference<'t>> {
        Self::passed_reference(parameter, argument)
            .filter(|passed| self.may_be_unsized(passed.referent))
    }

    pub fn may_be_unsized(&self, referent: &Type) -> bool {
        matches!(referent, Type::Generic(_)) || self.declared.is_held_as_view(referent)
    }

    pub fn lent(&self, parameters: &[Type]) -> Vec<Type> {
        (parameters.iter().cloned())
            .map(|parameter| {
                if self.declared.is_held_as_view(&parameter) {
                    Type::shared(parameter)
                } else {
                    parameter
                }
            })
            .collect()
    }

    pub fn borrowed_positions(
        &self,
        parameters: &[Type],
        arguments: &[TypedArgument],
        held: impl Fn(&PassedReference<'_>) -> bool,
    ) -> Vec<usize> {
        (parameters.iter().zip(arguments).enumerate())
            .filter(|(_, (parameter, argument))| {
                self.passed_view(parameter, argument)
                    .is_some_and(|passed| held(&passed))
            })
            .map(|(position, _)| position)
            .collect()
    }

    pub fn write_borrows(
        callee_type: &mut Type,
        arguments: &mut [TypedArgument],
        positions: &[usize],
    ) {
        for position in positions {
            let argument = &mut arguments[*position];
            argument.write_shared_borrow();
            if let Type::Function(_, parameters, _) = callee_type {
                parameters[*position] = argument.value.ty.clone();
            }
        }
    }
}
