use std::rc::Rc;

use super::changed_place::ChangedPlace;
use super::fragment::{Code, Fragment};
use super::pending_read::PendingRead;
use super::preceded_code::PrecededCode;
use crate::core::RustTemplate;
use crate::ownership::CallForm;
use crate::types::{
    ArgumentChanges, ArgumentOrder, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub(super) struct BoundReads<'e> {
    callee: &'e TypedExpr,
    order: ArgumentOrder<'e>,
    position: usize,
    last_read: usize,
    assigned_value: Option<PendingRead>,
    owner_reads: Option<std::vec::IntoIter<PendingRead>>,
    statements: Vec<Fragment>,
    arguments: Vec<TypedArgument>,
}

impl<'e> BoundReads<'e> {
    pub(super) fn beside_a_change(
        call: PassedCall<'e>,
        form: &CallForm<Rc<RustTemplate>>,
        program: &'e TypedProgram,
    ) -> Option<Self> {
        let order = ArgumentOrder::new(program);
        let changing = match form {
            CallForm::Template(template) => order.changing_call(call, Some(&template.template)),
            CallForm::TraitMethod(_) => order.changing_call(call, None),
            _ => None,
        }?;
        let owner_reads = order.owner_reads_beside_a_tied_closure(&changing);
        let pending =
            |(position, place): (usize, &TypedExpr)| PendingRead::of_place(position, place.clone());
        Some(Self {
            callee: call.callee,
            order,
            position: 0,
            last_read: changing.last_read(),
            assigned_value: (order.value_read_first(&changing))
                .map(|(position, value)| PendingRead::of_argument(position, value.clone())),
            owner_reads: owner_reads.map(|reads| {
                reads
                    .into_iter()
                    .map(pending)
                    .collect::<Vec<_>>()
                    .into_iter()
            }),
            statements: Vec::new(),
            arguments: call.arguments.to_vec(),
        })
    }

    pub(super) fn next_read(&mut self) -> Option<PendingRead> {
        self.assigned_value
            .take()
            .or_else(|| self.next_read_in_order())
    }

    fn next_read_in_order(&mut self) -> Option<PendingRead> {
        match &mut self.owner_reads {
            Some(reads) => reads.next(),
            None => self.next_argument_read(),
        }
    }

    fn next_argument_read(&mut self) -> Option<PendingRead> {
        while self.position <= self.last_read {
            let position = self.position;
            if let Some(place) = self.place_at(position) {
                return Some(PendingRead::of_place(position, place));
            }
            self.position += 1;
            if let Some(read) = self.read_at(position) {
                return Some(PendingRead::of_argument(position, read));
            }
        }
        None
    }

    pub(super) fn bind(&mut self, read: PendingRead, temporary: &str, value: PrecededCode) {
        self.statements.push(Fragment::Newline);
        self.statements.extend(value.bind(temporary));
        let position = read.position();
        let argument = &mut self.arguments[position];
        let parameters = self.callee.ty.parameters().unwrap_or_default();
        let ty = parameters.get(position).unwrap_or(&argument.value.ty);
        read.replace_in(argument, ty.clone(), temporary);
    }

    pub(super) fn call(&self) -> PassedCall<'_> {
        PassedCall {
            callee: self.callee,
            arguments: &self.arguments,
        }
    }

    pub(super) fn before(mut self, call: Code) -> Code {
        self.statements.push(Fragment::Newline);
        self.statements.extend(call.fragments);
        Code::block(Fragment::braced(self.statements))
    }

    fn place_at(&self, position: usize) -> Option<TypedExpr> {
        let value = &self.arguments[position].value;
        let is_closure = matches!(value.kind, TypedExprKind::Fn(_));
        is_closure
            .then(|| {
                (self.changes_after(position).reads_in(value).first()).map(|read| (*read).clone())
            })
            .flatten()
    }

    fn read_at(&self, position: usize) -> Option<TypedArgument> {
        let argument = &self.arguments[position];
        let is_bound =
            !self.is_written_in_place(position) && ChangedPlace::of_argument(argument).is_none();
        is_bound.then(|| argument.clone())
    }

    fn is_written_in_place(&self, position: usize) -> bool {
        let value = &self.arguments[position].value;
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(_)) | TypedExprKind::Fn(_) => true,
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => !self.changes_after(position).reach(value),
            _ => false,
        }
    }

    fn changes_after(&self, position: usize) -> ArgumentChanges {
        (self.order).changes_made_by(&self.arguments[position + 1..=self.last_read])
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::BoundReads;
    use crate::core::RustTemplate;
    use crate::emit::test_program::TestProgram;
    use crate::ownership::CallForm;
    use crate::types::{
        PassedCall, ProgramDefinitions, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
    };

    struct ReadsFixture;

    impl ReadsFixture {
        const DEFINITIONS: &'static str = "(defstruct cat :age int :items (vec int))\n(defstruct dog :age int :items (vec int))\n(def push-sum! (rust \"{0}.push({1}() + {2})\" (fn ((mut (vec int)) (fn-mut () int) int) unit)))\n(def push-both! (rust \"{0}.extend([{1}, {2}])\" (fn ((mut (vec int)) int int) unit)))\n(def store! (rust \"{0}[{1}] = {2}\" (fn ((mut (vec int)) int int) unit)))\n(defn main ()\n  (local c (->cat 1 (vec)))\n  (local d (->dog 1 (vec)))\n  (fill! c)\n  (fill! d))\n";

        fn first_read(change: &str) -> Option<String> {
            let source = format!(
                "{}(defn fill! (x)\n  (local n 1)\n  (local m 1)\n  (local r {change})\n  r)",
                Self::DEFINITIONS
            );
            let program = TestProgram::new(source.leak());
            let call = PassedCall::of(program.last_let_value("fill!")).expect("a call");
            BoundReads::beside_a_change(
                call,
                &Self::form_of(call.callee, program.program()),
                program.program(),
            )?
            .next_read()
            .map(|read| read.name())
        }

        fn form_of<'e>(
            callee: &TypedExpr,
            program: &TypedProgram,
        ) -> CallForm<'e, Rc<RustTemplate>> {
            let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = callee.kind else {
                panic!("the callee is no definition")
            };
            let definition = ProgramDefinitions::new(program).find(binding);
            match definition.map(|definition| &definition.value.kind) {
                Some(TypedExprKind::Leaf(TypedLeaf::Rust(template))) => {
                    CallForm::Template(Rc::clone(template))
                }
                _ => panic!("the callee is no template"),
            }
        }
    }

    #[test]
    fn a_closure_that_changes_another_local_stays_in_place() {
        let change = "(push-sum! (:items x) (fn () (set! m 2) m) (do (set! n 3) (:age x)))";
        let read = ReadsFixture::first_read(change);
        assert_eq!(read.as_deref(), Some("call_argument_2"));
    }

    #[test]
    fn a_closure_that_reads_what_a_later_argument_changes_holds_its_capture() {
        let change = "(push-sum! (:items x) (fn () n) (do (set! n 3) (:age x)))";
        let read = ReadsFixture::first_read(change);
        assert_eq!(read.as_deref(), Some("call_read_1"));
    }

    #[test]
    fn a_closure_that_shares_a_change_leaves_only_the_owner_read_to_bind() {
        let change = "(push-sum! (:items x) (fn () (set! n 2) n) (do (set! n 3) (:age x)))";
        let read = ReadsFixture::first_read(change);
        assert_eq!(read.as_deref(), Some("call_read_2"));
    }

    #[test]
    fn a_literal_stays_in_the_call() {
        let read = ReadsFixture::first_read("(push-both! (:items x) 7 (:age x))");
        assert_eq!(read.as_deref(), Some("call_argument_2"));
    }

    #[test]
    fn a_local_that_no_later_argument_changes_stays_in_the_call() {
        let change = "(push-both! (:items x) m (do (set! n 3) (:age x)))";
        let read = ReadsFixture::first_read(change);
        assert_eq!(read.as_deref(), Some("call_argument_2"));
    }

    #[test]
    fn a_local_that_a_later_argument_changes_is_bound() {
        let change = "(push-both! (:items x) n (do (set! n 3) (:age x)))";
        let read = ReadsFixture::first_read(change);
        assert_eq!(read.as_deref(), Some("call_argument_1"));
    }

    #[test]
    fn a_stored_value_that_changes_the_index_is_bound_before_it() {
        let change = "(store! (:items x) (:age x) (do (set! (:age x) 2) 5))";
        let read = ReadsFixture::first_read(change);
        assert_eq!(read.as_deref(), Some("call_argument_2"));
    }

    #[test]
    fn a_stored_value_that_leaves_the_index_alone_stays_in_the_assignment() {
        let change = "(store! (:items x) (:age x) m)";
        let read = ReadsFixture::first_read(change);
        assert_eq!(read.as_deref(), Some("call_argument_1"));
    }

    #[test]
    fn a_change_beside_no_read_of_the_owner_binds_nothing() {
        let read = ReadsFixture::first_read("(push-both! (:items x) m n)");
        assert_eq!(read, None);
    }
}
