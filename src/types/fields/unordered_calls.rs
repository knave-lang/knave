use super::field_changes::FieldChanges;
use super::field_reader::FieldReader;
use super::program_drops::ProgramDrops;
use super::shown_values::ShownValues;
use crate::types::call_order::{ArgumentOrder, ChangingCall};
use crate::types::clause_choice::ClauseChoice;
use crate::types::passing::PassedCall;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use crate::types::written_refusal::ChangeRefusal;

pub(in crate::types) struct UnorderedCalls<'p> {
    program: &'p TypedProgram,
    reader: &'p FieldReader,
    order: ArgumentOrder<'p>,
    clauses: ClauseChoice<'p>,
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
            order: ArgumentOrder::new(program),
            clauses: ClauseChoice::new(program),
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
        let possible = self.possible_changes(call);
        if possible.iter().all(Option::is_none) {
            None
        } else if let Some(value) = self.shown.first_beside(expr, statement) {
            Some(ChangeRefusal::HoldsAShownValue(value.span))
        } else if self.order.can_be_kept_by_each(&possible) {
            None
        } else {
            Some(ChangeRefusal::RunsAClosureBeforeARead(expr.span))
        }
    }

    fn changes_the_field(&self, call: PassedCall) -> bool {
        let changes = FieldChanges::new(self.reader, &self.program.ownership.parameter_modes);
        (changes.arguments_of(call).into_iter()).any(|(_, place)| changes.reads_owner(place))
    }

    fn possible_changes<'e>(&self, call: PassedCall<'e>) -> Vec<Option<ChangingCall<'e>>> {
        if self.is_a_trait_method(call.callee) {
            return vec![self.order.changing_call(call, None)];
        }
        self.clauses
            .read_possible_templates(call.callee, &self.reader.read, |template| {
                self.order.changing_call(call, Some(template.text()))
            })
    }

    fn is_a_trait_method(&self, callee: &TypedExpr) -> bool {
        let methods = self.program.declarations.traits().methods();
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) if methods.get(binding).is_some())
    }
}
