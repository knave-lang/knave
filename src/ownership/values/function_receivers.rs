use std::rc::Rc;

use super::function_parameter::FunctionParameter;
use crate::ownership::constructor_fields::ConstructorFields;
use crate::types::{CalledFunction, TemplateBorrows, TypedExpr, TypedModule};

pub(super) enum FunctionReceiver {
    Field(Rc<str>),
    Template,
    Parameter(FunctionParameter),
    Unknown,
}

pub(super) struct FunctionReceivers<'a> {
    constructors: ConstructorFields,
    templates: &'a TemplateBorrows,
}

impl<'a> FunctionReceivers<'a> {
    pub(super) fn new(modules: &[TypedModule], templates: &'a TemplateBorrows) -> Self {
        Self {
            constructors: ConstructorFields::of(modules),
            templates,
        }
    }

    pub(super) fn of_argument(&self, callee: &TypedExpr, position: usize) -> FunctionReceiver {
        if self.templates.is_template(callee) {
            return FunctionReceiver::Template;
        }
        let Some(function) = CalledFunction::global(callee) else {
            return FunctionReceiver::Unknown;
        };
        self.constructors.stored_at(function, position).map_or(
            FunctionReceiver::Parameter(FunctionParameter { function, position }),
            FunctionReceiver::Field,
        )
    }
}
