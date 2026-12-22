use super::display::TypeDisplay;
use super::problems::{MismatchContext, TypeProblems};
use super::spelled_apart::SpelledApart;
use super::ty::Type;
use super::typed::{TypedDefinition, TypedProgram};
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub struct NamedFunctionTypes {
    signature: Span,
    expected: Type,
    inferred: Type,
}

impl NamedFunctionTypes {
    pub fn of(definition: &TypedDefinition) -> Option<Self> {
        Some(Self {
            signature: definition.named_function()?.signature?,
            expected: definition.scheme.body.clone(),
            inferred: definition.built_call()?.callee.ty.clone(),
        })
    }

    pub fn mismatch(
        &self,
        program: &TypedProgram,
        name: Span,
        taken: &[Type],
    ) -> Option<Diagnostic> {
        let found = [self.inferred.clone(), self.passed_as(taken)]
            .into_iter()
            .find(|found| *found != self.expected)?;
        let display = TypeDisplay::new(&program.bindings, &program.generics)
            .with_projections(program.declarations.traits().table().projections());
        let (expected, found) = SpelledApart::new(display).pair(&self.expected, &found);
        Some(TypeProblems::mismatch(
            &format!("`{expected}`"),
            &format!("`{found}`"),
            name,
            MismatchContext::Signature {
                signature: self.signature,
            },
        ))
    }

    fn passed_as(&self, taken: &[Type]) -> Type {
        let Type::Function(kind, parameters, result) = &self.inferred else {
            return self.inferred.clone();
        };
        let parameters = (parameters.iter().zip(taken))
            .map(|(parameter, taken)| Self::lent_as(parameter, taken))
            .collect();
        Type::Function(*kind, parameters, result.clone())
    }

    fn lent_as(parameter: &Type, taken: &Type) -> Type {
        match taken {
            _ if parameter.is_reference() => parameter.clone(),
            Type::Ref(lifetime, _) => Type::Ref(*lifetime, Box::new(parameter.clone())),
            Type::Mut(lifetime, _) => Type::Mut(*lifetime, Box::new(parameter.clone())),
            _ => parameter.clone(),
        }
    }
}
