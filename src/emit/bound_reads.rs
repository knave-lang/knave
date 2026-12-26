use super::changed_place::ChangedPlace;
use super::fragment::{Code, Fragment};
use super::pending_read::PendingRead;
use super::preceded_code::PrecededCode;
use crate::ownership::ArgumentChanges;
use crate::types::{PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct BoundReads<'e> {
    callee: &'e TypedExpr,
    position: usize,
    last_read: usize,
    statements: Vec<Fragment>,
    arguments: Vec<TypedArgument>,
}

impl<'e> BoundReads<'e> {
    pub(super) fn beside_a_change(call: PassedCall<'e>, last_read: usize) -> Self {
        Self {
            callee: call.callee,
            position: 0,
            last_read,
            statements: Vec::new(),
            arguments: call.arguments.to_vec(),
        }
    }

    pub(super) fn next_read(&mut self) -> Option<PendingRead> {
        while self.position <= self.last_read {
            let position = self.position;
            if let Some(capture) = self.capture_at(position) {
                return Some(PendingRead::of_capture(position, capture));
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

    fn capture_at(&self, position: usize) -> Option<TypedExpr> {
        let value = &self.arguments[position].value;
        let changes = self.changes_after(position);
        let is_closure = matches!(value.kind, TypedExprKind::Fn(_));
        (is_closure && !changes.meet_a_change_in(value))
            .then(|| changes.first_read_in(value).cloned())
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
            TypedExprKind::Leaf(TypedLeaf::Literal(_)) => true,
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => !self.changes_after(position).reach(value),
            TypedExprKind::Fn(_) => !self.changes_after(position).meet_a_change_in(value),
            _ => false,
        }
    }

    fn changes_after(&self, position: usize) -> ArgumentChanges {
        ArgumentChanges::made_by(&self.arguments[position + 1..=self.last_read])
    }
}

#[cfg(test)]
mod tests {
    use super::BoundReads;
    use crate::emit::test_program::TestProgram;
    use crate::types::PassedCall;

    struct ReadsFixture {
        program: TestProgram,
    }

    impl ReadsFixture {
        const CHANGE: usize = 1;
        const CHANGES_THE_SAME_LOCAL: &'static str = "(def total! (rust \"{0}() + {1}\" (fn ((fn-mut () int) int) int)))\n\n(defn main ()\n  (local n 1)\n  (local r (total! (fn () (set! n 2) n) (do (set! n 3) n)))\n  (println r))";
        const CHANGES_ANOTHER_LOCAL: &'static str = "(def total! (rust \"{0}() + {1}\" (fn ((fn-mut () int) int) int)))\n\n(defn main ()\n  (local n 1)\n  (local m 1)\n  (local r (total! (fn () (set! m 2) m) (do (set! n 3) n)))\n  (println r))";
        const READS_THE_LOCAL: &'static str = "(def total! (rust \"{0}() + {1}\" (fn ((fn-mut () int) int) int)))\n\n(defn main ()\n  (local n 1)\n  (local r (total! (fn () n) (do (set! n 3) n)))\n  (println r))";

        fn new(source: &'static str) -> Self {
            Self {
                program: TestProgram::new(source),
            }
        }

        fn reads(&self) -> BoundReads<'_> {
            let call = self.program.last_let_value("main");
            let call = PassedCall::of(call).expect("the last value is a call");
            BoundReads::beside_a_change(call, Self::CHANGE)
        }

        fn first_read(source: &'static str) -> Option<String> {
            Self::new(source)
                .reads()
                .next_read()
                .map(|read| read.name())
        }
    }

    #[test]
    fn a_closure_that_meets_a_later_change_with_its_own_is_bound_whole() {
        let read = ReadsFixture::first_read(ReadsFixture::CHANGES_THE_SAME_LOCAL);
        assert_eq!(read.as_deref(), Some("call_argument_0"));
    }

    #[test]
    fn a_closure_that_changes_another_local_stays_in_place() {
        let read = ReadsFixture::first_read(ReadsFixture::CHANGES_ANOTHER_LOCAL);
        assert_eq!(read.as_deref(), Some("call_argument_1"));
    }

    #[test]
    fn a_closure_that_reads_what_a_later_argument_changes_holds_its_capture() {
        let read = ReadsFixture::first_read(ReadsFixture::READS_THE_LOCAL);
        assert_eq!(read.as_deref(), Some("call_capture_0"));
    }
}
