use super::display::TypeDisplay;
use super::problems::{MismatchContext, TypeProblems};
use super::spelled_apart::SpelledApart;
use super::ty::Type;
use super::typed::{TypedDefinition, TypedProgram};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub struct NamedFunctionTypes {
    function: BindingId,
    signature: Span,
    expected: Type,
    inferred: Type,
}

impl NamedFunctionTypes {
    pub fn of(definition: &TypedDefinition) -> Option<Self> {
        let function = definition.named_function()?;
        Some(Self {
            function: function.binding,
            signature: function.signature?,
            expected: definition.scheme.body.clone(),
            inferred: definition.built_call()?.callee.ty.clone(),
        })
    }

    pub fn mismatch(&self, program: &TypedProgram, name: Span, taken: &[Type]) -> Diagnostic {
        let found = if self.inferred == self.expected {
            self.passed_as(taken, &self.accepted_parameters(program))
        } else {
            self.inferred.clone()
        };
        let display = TypeDisplay::new(&program.bindings, &program.generics)
            .with_projections(program.declarations.traits().table().projections());
        let (expected, found) = SpelledApart::new(display).pair(&self.expected, &found);
        TypeProblems::mismatch(
            &format!("`{expected}`"),
            &format!("`{found}`"),
            name,
            MismatchContext::Signature {
                signature: self.signature,
            },
        )
    }

    fn accepted_parameters(&self, program: &TypedProgram) -> Vec<Type> {
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .find(|definition| definition.binding == self.function)
            .and_then(|definition| definition.scheme.body.parameters())
            .map_or_else(Vec::new, <[Type]>::to_vec)
    }

    fn passed_as(&self, taken: &[Type], accepted: &[Type]) -> Type {
        let Type::Function(kind, parameters, result) = &self.inferred else {
            return self.inferred.clone();
        };
        let parameters = (parameters.iter().enumerate())
            .map(|(position, parameter)| {
                let parameter = Self::accepted_as(parameter, accepted.get(position));
                Self::lent_as(parameter, taken.get(position))
            })
            .collect();
        Type::Function(*kind, parameters, result.clone())
    }

    fn accepted_as(parameter: &Type, accepted: Option<&Type>) -> Type {
        match (parameter, accepted) {
            (Type::Function(_, parameters, result), Some(Type::Function(kind, _, _))) => {
                Type::Function(*kind, parameters.clone(), result.clone())
            }
            _ => parameter.clone(),
        }
    }

    fn lent_as(parameter: Type, taken: Option<&Type>) -> Type {
        match taken {
            _ if parameter.is_reference() => parameter,
            Some(Type::Ref(lifetime, _)) => Type::Ref(*lifetime, Box::new(parameter)),
            Some(Type::Mut(lifetime, _)) => Type::Mut(*lifetime, Box::new(parameter)),
            _ => parameter,
        }
    }
}
