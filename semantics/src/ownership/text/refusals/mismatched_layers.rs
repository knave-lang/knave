use super::element_text_problems::{ElementTextProblems, LayeredElement, TextLayers};
use crate::core::PrimitiveType;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::ownership::Subtree;
use crate::ownership::text::text_names::TextNames;
use crate::ownership::text::text_program::rewritten_functions::RewrittenFunctions;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct MismatchedLayers<'p> {
    program: &'p TypedProgram,
    functions: &'p RewrittenFunctions,
    names: TextNames<'p>,
}

impl<'p> MismatchedLayers<'p> {
    pub fn of(program: &'p TypedProgram, functions: &'p RewrittenFunctions) -> Self {
        Self {
            program,
            functions,
            names: TextNames::new(program),
        }
    }

    pub fn check(&self) -> Diagnostics {
        (self.program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| self.functions.include(definition))
            .flat_map(|definition| Subtree::of(&definition.value))
            .filter_map(PassedCall::of)
            .flat_map(|call| self.of_call(&call))
            .collect()
    }

    fn of_call(&self, call: &PassedCall<'_>) -> Vec<Diagnostic> {
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        (call.arguments.iter().zip(parameters).enumerate())
            .filter_map(|(position, (argument, parameter))| {
                let (held, wanted) = Self::compared(argument, parameter)?;
                Some(ElementTextProblems::at_another_layer(&LayeredElement {
                    span: argument.value.span,
                    parameter: self.parameter_name(call.callee, position),
                    held,
                    wanted,
                }))
            })
            .collect()
    }

    fn compared(argument: &TypedArgument, parameter: &Type) -> Option<(TextLayers, TextLayers)> {
        if argument.borrow == Borrow::Passthrough {
            return None;
        }
        Self::inside(
            argument.value.ty.innermost_referent(),
            parameter.innermost_referent(),
        )
    }

    fn inside(held: &Type, wanted: &Type) -> Option<(TextLayers, TextLayers)> {
        let (Type::Named(held, held_parts), Type::Named(wanted, wanted_parts)) = (held, wanted)
        else {
            return None;
        };
        if held != wanted {
            return None;
        }
        (held_parts.iter().zip(wanted_parts)).find_map(|(held, wanted)| Self::part(held, wanted))
    }

    fn part(held: &Type, wanted: &Type) -> Option<(TextLayers, TextLayers)> {
        match (Self::layers_of(held), Self::layers_of(wanted)) {
            (Some(held), Some(wanted)) => (held != wanted).then_some((held, wanted)),
            _ => Self::inside(held, wanted),
        }
    }

    fn layers_of(text: &Type) -> Option<TextLayers> {
        let views = *text.innermost_referent() == Type::Primitive(PrimitiveType::Str);
        match text.reference_depth() {
            1 if views => Some(TextLayers::View),
            2.. if views => Some(TextLayers::ReferenceToAView),
            _ => None,
        }
    }

    fn parameter_name(&self, callee: &TypedExpr, position: usize) -> Option<String> {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = &callee.kind else {
            return None;
        };
        (self.names.parameter_at(*function, position)).map(str::to_string)
    }
}
