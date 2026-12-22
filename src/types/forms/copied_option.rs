use super::{CopiedOptionTyping, SyntheticCall};
use crate::diagnostic::Diagnostic;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct CopiedOption {
    lent: Type,
    element: Type,
    copied: Type,
}

impl CopiedOption {
    pub(in crate::types) fn of<C: CopiedOptionTyping>(
        context: &C,
        option: &TypedExpr,
    ) -> Option<Self> {
        let lent = context.resolve(&option.ty);
        let Type::Named(binding, arguments) = &lent else {
            return None;
        };
        let [Type::Ref(_, element)] = arguments.as_slice() else {
            return None;
        };
        let may_copy = !option.is_written_form()
            && lent.shares_head_with(&context.option_of(Type::unit()))
            && (matches!(**element, Type::Var(_)) || Self::holds_copy_value(context, element));
        may_copy.then(|| Self {
            copied: Type::Named(*binding, vec![element.as_ref().clone()]),
            element: element.as_ref().clone(),
            lent: lent.clone(),
        })
    }

    pub(in crate::types) fn default_position<C: CopiedOptionTyping>(
        &self,
        context: &C,
        parameters: &[Type],
        position: usize,
    ) -> Option<usize> {
        let parameters: Vec<Type> = (parameters.iter())
            .map(|parameter| context.resolve(parameter))
            .collect();
        let item = self.open_item(&parameters[position])?;
        let mut others = (parameters.iter().enumerate())
            .filter(|(other, parameter)| *other != position && parameter.contains(item));
        let (default, parameter) = others.next()?;
        let is_only_default = default > position && parameter == item && others.next().is_none();
        is_only_default.then_some(default)
    }

    pub(in crate::types) fn copies_beside<C: CopiedOptionTyping>(
        &self,
        context: &C,
        default: &TypedExpr,
    ) -> bool {
        let default = context.resolve(&default.ty);
        !default.is_reference()
            && [&self.element, &default]
                .into_iter()
                .any(|value| Self::holds_copy_value(context, value))
    }

    pub(in crate::types) fn copy_out<C: CopiedOptionTyping>(
        self,
        context: &mut C,
        option: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let span = option.span;
        context.type_synthetic_call(SyntheticCall {
            signature: SyntheticSignature {
                template: SyntheticTemplate::COPY_OUT_OF_OPTION.text(),
                parameters: vec![self.lent],
                result: self.copied,
            },
            value: option,
            arguments: &[],
            span,
        })
    }

    fn holds_copy_value<C: CopiedOptionTyping>(context: &C, value: &Type) -> bool {
        match value {
            Type::Var(var) => context.literal_kind(*var).is_some(),
            value => context.is_small_copy(value),
        }
    }

    fn open_item<'p>(&self, parameter: &'p Type) -> Option<&'p Type> {
        match parameter {
            Type::Named(_, arguments) if parameter.shares_head_with(&self.lent) => arguments
                .first()
                .filter(|item| matches!(item, Type::Var(_))),
            _ => None,
        }
    }
}
