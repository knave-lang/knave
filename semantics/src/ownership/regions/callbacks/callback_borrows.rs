use rustc_hash::FxHashSet;

use super::entered_locals::EnteredLocals;
use super::passed_callbacks::PassedCallbacks;
use super::{CallbackTables, VisitedCallees};
use crate::core::BindingId;
use crate::ownership::bound_locals::BoundLocal;
use crate::ownership::loan_slots::{AddedReference, CoercedReferences, WantedSlots};
use crate::ownership::result_source::{KeptArgument, ResultSource};
use crate::types::{
    PassedCall, PositionTie, Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedStructExpr,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Place {
    FunctionBody,
    Callback,
}

pub struct CallbackBorrows<'w, 'r, 'e> {
    tables: &'w CallbackTables<'r>,
    callees: &'w mut VisitedCallees<'r>,
    bound: EnteredLocals<'w, 'r, 'e>,
    place: Place,
    followed: FxHashSet<(Place, BindingId, WantedSlots)>,
    borrowed: FxHashSet<BindingId>,
}

impl<'w, 'r, 'e> CallbackBorrows<'w, 'r, 'e> {
    pub fn returned_by(
        lambda: &'e TypedLambda,
        tables: &'w CallbackTables<'r>,
        callees: &'w mut VisitedCallees<'r>,
    ) -> FxHashSet<BindingId> {
        let mut borrows = Self {
            tables,
            callees,
            bound: EnteredLocals::new(&tables.parts),
            place: Place::FunctionBody,
            followed: FxHashSet::default(),
            borrowed: FxHashSet::default(),
        };
        borrows.follow_the_result(lambda, &WantedSlots::all());
        borrows.borrowed
    }

    fn follow_the_callback(&mut self, callback: &'e TypedLambda, wanted: &WantedSlots) {
        self.place = Place::Callback;
        self.follow_the_result(callback, wanted);
        self.place = Place::FunctionBody;
    }

    fn follow_the_result(&mut self, lambda: &'e TypedLambda, wanted: &WantedSlots) {
        self.bound.enter(lambda);
        if let Some(result) = lambda.body.tail() {
            self.follow(result, wanted);
        }
    }

    fn follow(&mut self, value: &'e TypedExpr, wanted: &WantedSlots) {
        if self.may_lend(value, wanted) {
            self.follow_a_borrower(value, wanted);
        }
    }

    fn may_lend(&self, value: &TypedExpr, wanted: &WantedSlots) -> bool {
        !wanted.is_empty() && self.callees.rules().carries_borrow(&value.ty)
    }

    fn follow_a_borrower(&mut self, value: &'e TypedExpr, wanted: &WantedSlots) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.follow_a_name((*binding, value), wanted);
            }
            TypedExprKind::Borrow(_, lent) => self.follow(lent, &wanted.of_the_referent()),
            TypedExprKind::Control(control) => {
                (control.results().into_iter())
                    .for_each(|result| self.follow_as(result, &value.ty, wanted));
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
                if self.tables.fields.added_reference(value) == AddedReference::ToTheField =>
            {
                self.follow(owner, &WantedSlots::all());
            }
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, _)) => {
                self.follow_an_update((value, base), wanted);
            }
            TypedExprKind::Struct(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Try { .. } => self.follow_the_held_parts(value, wanted),
            _ => {
                if let Some(call) = PassedCall::of(value) {
                    self.follow_a_call(call, &value.ty, wanted);
                }
            }
        }
    }

    fn follow_a_name(&mut self, (binding, name): (BindingId, &'e TypedExpr), wanted: &WantedSlots) {
        if self.followed.insert((self.place, binding, wanted.clone())) {
            self.follow_a_binding((binding, name), wanted);
        }
    }

    fn follow_a_binding(
        &mut self,
        (binding, name): (BindingId, &'e TypedExpr),
        wanted: &WantedSlots,
    ) {
        match self.bound.of(name) {
            Some(BoundLocal::Value(bound)) => self.follow_as(bound, &name.ty, wanted),
            Some(BoundLocal::LoopBinder(looped)) => self.follow_as(looped.start, &name.ty, wanted),
            Some(
                BoundLocal::Whole(_, taken)
                | BoundLocal::PartOf(_, taken)
                | BoundLocal::Untraced(taken),
            ) => {
                let wanted = self.tables.held.of_the_match(taken, name, wanted);
                self.follow(taken.matched(), &wanted);
            }
            Some(BoundLocal::Unresolved) | None => {
                self.borrowed.insert(binding);
            }
        }
    }

    fn follow_as(&mut self, value: &'e TypedExpr, read_as: &Type, wanted: &WantedSlots) {
        self.follow(
            value,
            &CoercedReferences::between(&value.ty, read_as).behind(wanted),
        );
    }

    fn follow_the_held_parts(&mut self, holder: &'e TypedExpr, wanted: &WantedSlots) {
        for (part, wanted) in self.tables.held.of(holder, wanted) {
            self.follow(part, &wanted);
        }
    }

    fn follow_an_update(
        &mut self,
        (update, base): (&'e TypedExpr, &'e TypedExpr),
        wanted: &WantedSlots,
    ) {
        let parts = self.tables.held.of(update, wanted);
        let replaces_what_is_wanted = (parts.iter())
            .any(|(part, wanted)| !std::ptr::eq(*part, base) && self.may_lend(part, wanted));
        for (part, wanted) in parts {
            if !(replaces_what_is_wanted && std::ptr::eq(part, base)) {
                self.follow(part, &wanted);
            }
        }
    }

    fn follow_a_call(&mut self, call: PassedCall<'e>, read_as: &Type, wanted: &WantedSlots) {
        if self.place == Place::Callback && Self::may_run_a_closure(call) {
            return;
        }
        let returned = call.callee.ty.function_result().unwrap_or(read_as);
        let wanted = &CoercedReferences::between(returned, read_as).behind(wanted);
        match (&call.callee.kind, self.closure_of(call.callee)) {
            (TypedExprKind::Fn(looped), _) => self.follow_the_result(looped, wanted),
            (_, Some(closure)) => self.follow_the_callback(closure, wanted),
            (_, None) => self.follow_what_is_passed(call, wanted),
        }
    }

    fn may_run_a_closure(call: PassedCall<'_>) -> bool {
        let calls_a_closure = matches!(call.callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)));
        calls_a_closure || (call.arguments.iter()).any(|passed| passed.value.ty.holds_function())
    }

    fn closure_of(&self, function: &'e TypedExpr) -> Option<&'e TypedLambda> {
        match (&function.kind, self.bound.of(function)) {
            (TypedExprKind::Fn(closure), _) => Some(closure),
            (_, Some(BoundLocal::Value(bound))) => self.closure_of(bound),
            _ => None,
        }
    }

    fn follow_what_is_passed(&mut self, call: PassedCall<'e>, wanted: &WantedSlots) {
        let callbacks = PassedCallbacks::of(call, |function| self.closure_of(function));
        for position in 0..call.arguments.len() {
            let links = callbacks.links_from(position, &self.tables.signatures);
            let wanted = wanted.reaching(&links);
            match callbacks.at(position) {
                Some(callback) => self.follow_the_callback(callback, &wanted),
                None => self.follow_an_argument(call, position, &wanted),
            }
        }
    }

    fn follow_an_argument(&mut self, call: PassedCall<'e>, position: usize, wanted: &WantedSlots) {
        if !self.may_be_returned(call, position) {
            return;
        }
        let argument = &call.arguments[position];
        let kept = KeptArgument::new(argument, call.parameter(position), wanted.clone());
        let program = self.callees.rules().program();
        let source = ResultSource::kept_by_call(PositionTie::Held, kept, program);
        self.follow(source.argument(), source.wanted());
    }

    fn may_be_returned(&mut self, call: PassedCall<'_>, position: usize) -> bool {
        if Self::is_written_by_the_compiler(call.callee) {
            let argument = &call.arguments[position].value;
            return position == 0 && self.holds_one_borrow_path(&argument.ty);
        }
        let Some((definition, lambda)) = self.tables.signatures.function(call.callee) else {
            return !self.tables.signatures.leave_out(call.callee, position);
        };
        let holds_a_borrow = (lambda.params.get(position))
            .is_some_and(|parameter| self.callees.rules().carries_borrow(&parameter.ty));
        !holds_a_borrow || (self.callees.parameters_of(definition.binding)).shares(position)
    }

    fn is_written_by_the_compiler(callee: &TypedExpr) -> bool {
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(template)) if !template.has_written_type())
    }

    fn holds_one_borrow_path(&self, ty: &Type) -> bool {
        let held = self.tables.fields.parts().slots().of(ty);
        (held.windows(2)).all(|borrows| borrows[1].is_beneath(&borrows[0]))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::{CallbackBorrows, CallbackTables, VisitedCallees};
    use crate::core::BindingId;
    use crate::ownership::regions::callee_visit::CalleeVisit;
    use crate::ownership::regions::checked_program::CheckedProgram;
    use crate::ownership::regions::definition_stores::DefinitionStores;
    use crate::ownership::regions::region_rules::RegionRules;
    use crate::ownership::regions::result_borrows::ResultBorrows;
    use crate::types::{DefinitionTable, Type, TypedProgram};

    struct CountedRules<'r> {
        rules: &'r dyn RegionRules,
        asked: Cell<usize>,
    }

    impl CountedRules<'_> {
        fn for_names_that_each_branch(names: usize) -> usize {
            let steps: Vec<String> = (1..=names)
                .map(|name| {
                    let before = name - 1;
                    format!("y{name} (if (> count {name}) y{before} y{before})")
                })
                .collect();
            let source = format!(
                "(defn chosen ((name (ref string)) (count int))
                   (first (unwrap (last (collect (map (iter (vec 1 2))
                     (fn (i) (let (y0 name {}) (pair y{names} i)))))))))
                 (defn main () (println (chosen (ref (str \"a\")) 1)))",
                steps.join(" ")
            );
            Self::asked_by_the_walk_of(&CheckedProgram::of(&source))
        }

        fn asked_by_the_walk_of(checked: &CheckedProgram) -> usize {
            let program = checked.program();
            let definitions = DefinitionTable::of(program);
            let borrows = ResultBorrows::new(program, &definitions);
            let counted = CountedRules {
                rules: &borrows,
                asked: Cell::new(0),
            };
            let mut callees = VisitedCallees::new(&counted, None);
            let chosen = checked.lambda("chosen");
            CallbackBorrows::returned_by(chosen, counted.callback_tables(), &mut callees);
            counted.asked.get()
        }
    }

    impl RegionRules for CountedRules<'_> {
        fn program(&self) -> &TypedProgram {
            self.rules.program()
        }

        fn carries_borrow(&self, ty: &Type) -> bool {
            self.asked.set(self.asked.get() + 1);
            self.rules.carries_borrow(ty)
        }

        fn callee_visit(&self, callee: BindingId) -> CalleeVisit {
            self.rules.callee_visit(callee)
        }

        fn stores_of(&self, definition: BindingId) -> Rc<DefinitionStores> {
            self.rules.stores_of(definition)
        }

        fn callback_tables(&self) -> &CallbackTables<'_> {
            self.rules.callback_tables()
        }

        fn is_parameter_of_a_value(&self, parameter: BindingId) -> bool {
            self.rules.is_parameter_of_a_value(parameter)
        }
    }

    #[test]
    fn a_name_that_each_branch_reads_is_followed_once() {
        let counts = [2, 4, 6].map(CountedRules::for_names_that_each_branch);
        assert_eq!(counts[2] - counts[1], counts[1] - counts[0]);
    }
}
