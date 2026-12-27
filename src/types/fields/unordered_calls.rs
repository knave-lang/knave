use super::field_changes::FieldChanges;
use super::field_reader::FieldReader;
use super::program_drops::ProgramDrops;
use super::shown_values::ShownValues;
use crate::types::call_order::{ArgumentOrder, ChangingCall};
use crate::types::passing::PassedCall;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use crate::types::written_refusal::ChangeRefusal;

pub(in crate::types) struct UnorderedCalls<'p> {
    program: &'p TypedProgram,
    reader: &'p FieldReader,
    shown: ShownValues<'p>,
}

impl<'p> UnorderedCalls<'p> {
    pub(in crate::types) fn new(
        program: &'p TypedProgram,
        reader: &'p FieldReader,
        drops: &'p ProgramDrops<'p>,
    ) -> Self {
        Self {
            program,
            reader,
            shown: ShownValues::new(program, drops),
        }
    }

    pub(in crate::types) fn first_in(&self, definition: &TypedExpr) -> Option<ChangeRefusal> {
        self.first_within(definition, definition)
    }

    fn first_within(&self, statement: &TypedExpr, expr: &TypedExpr) -> Option<ChangeRefusal> {
        self.refusal_at(statement, expr).or_else(|| {
            (expr.children().into_iter()).find_map(|child| {
                let starts_a_statement = ShownValues::starts_a_statement(expr, child);
                self.first_within(if starts_a_statement { child } else { statement }, child)
            })
        })
    }

    fn refusal_at(&self, statement: &TypedExpr, expr: &TypedExpr) -> Option<ChangeRefusal> {
        let call = PassedCall::of(expr).filter(|call| self.changes_the_field(*call))?;
        let changing = self.changing_call(call)?;
        let shown = self.shown.first_beside(expr, statement);
        if let Some(value) = shown {
            Some(ChangeRefusal::HoldsAShownValue(value.span))
        } else if ArgumentOrder::new(self.program).can_be_kept(&changing) {
            None
        } else {
            Some(ChangeRefusal::RunsAClosureBeforeARead(expr.span))
        }
    }

    fn changes_the_field(&self, call: PassedCall) -> bool {
        let changes = FieldChanges::new(self.reader, &self.program.ownership.parameter_modes);
        (changes.arguments_of(call).into_iter()).any(|(_, place)| changes.reads_owner(place))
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
