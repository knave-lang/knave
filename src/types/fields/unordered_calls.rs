use super::field_changes::FieldChanges;
use super::field_reader::FieldReader;
use crate::source::Span;
use crate::types::call_order::{ArgumentOrder, ChangingCall};
use crate::types::passing::PassedCall;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(in crate::types) struct UnorderedCalls<'p> {
    program: &'p TypedProgram,
    reader: &'p FieldReader,
}

impl<'p> UnorderedCalls<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram, reader: &'p FieldReader) -> Self {
        Self { program, reader }
    }

    pub(in crate::types) fn first_in(&self, expr: &TypedExpr) -> Option<Span> {
        if self.is_unordered(expr) {
            return Some(expr.span);
        }
        (expr.children().into_iter()).find_map(|child| self.first_in(child))
    }

    fn is_unordered(&self, expr: &TypedExpr) -> bool {
        PassedCall::of(expr).is_some_and(|call| {
            ArgumentOrder::passes_a_function(call)
                && self.changes_the_field(call)
                && self.breaks_the_order(call)
        })
    }

    fn changes_the_field(&self, call: PassedCall) -> bool {
        let changes = FieldChanges::new(self.reader, &self.program.ownership.parameter_modes);
        (changes.arguments_of(call).into_iter()).any(|(_, place)| changes.reads_owner(place))
    }

    fn breaks_the_order(&self, call: PassedCall) -> bool {
        (self.changing_call(call))
            .is_some_and(|call| !ArgumentOrder::new(self.program).can_be_kept(&call))
    }

    fn changing_call<'e>(&self, call: PassedCall<'e>) -> Option<ChangingCall<'e>> {
        let order = ArgumentOrder::new(self.program);
        if self.is_a_trait_method(call.callee) {
            return order.changing_call(call, None);
        }
        order.changing_call(call, Some(self.template_of(call.callee)?))
    }

    fn is_a_trait_method(&self, callee: &TypedExpr) -> bool {
        let methods = self.program.declarations.traits().methods();
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) if methods.get(binding).is_some())
    }

    fn template_of<'e>(&self, callee: &'e TypedExpr) -> Option<&'e str>
    where
        'p: 'e,
    {
        let value = match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                &ProgramDefinitions::new(self.program).find(binding)?.value
            }
            _ => callee,
        };
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => Some(&template.template),
            _ => None,
        }
    }
}
