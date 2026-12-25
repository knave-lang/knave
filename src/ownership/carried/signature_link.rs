use crate::types::{GenericParam, Type};

pub enum SignatureLink {
    Bound(Type, Type),
    HeldFunction(Type),
    PassedFunction(PassedFunction),
}

pub struct PassedFunction {
    pub position: usize,
    pub declared: Type,
    pub parameters: Vec<Type>,
    pub result: Type,
}

impl SignatureLink {
    pub fn all_in(params: &[GenericParam], parameters: &[Type]) -> Vec<Self> {
        let bounds = params.iter().flat_map(Self::of_bounds);
        let functions = (parameters.iter().enumerate())
            .flat_map(|(position, parameter)| Self::of_parameter(position, parameter));
        bounds.chain(functions).collect()
    }

    fn of_bounds(parameter: &GenericParam) -> impl Iterator<Item = Self> + '_ {
        (parameter.bounds.iter())
            .filter_map(|bound| bound.argument.clone())
            .map(|argument| Self::Bound(Type::Generic(parameter.id), argument))
    }

    fn of_parameter(position: usize, parameter: &Type) -> Vec<Self> {
        match parameter.innermost_referent() {
            declared @ Type::Function(_, parameters, result) => {
                vec![Self::PassedFunction(PassedFunction {
                    position,
                    declared: declared.clone(),
                    parameters: parameters.clone(),
                    result: (**result).clone(),
                })]
            }
            _ => Self::held_in(parameter),
        }
    }

    fn held_in(ty: &Type) -> Vec<Self> {
        match ty {
            Type::Function(..) => vec![Self::HeldFunction(ty.clone())],
            _ => (ty.parts().into_iter()).flat_map(Self::held_in).collect(),
        }
    }
}
