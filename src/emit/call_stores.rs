use super::carried_step::CarriedStep;
use super::owner_rules::OwnerRules;
use super::store_target::StoreTarget;
use crate::core::BindingId;
use crate::ownership::CarriedType;
use crate::types::owners::MentionedLocals;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

#[derive(Clone, Copy)]
pub struct CallStores<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> CallStores<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn targets_of<'e>(
        self,
        call: PassedCall<'e>,
        position: usize,
        carried: CarriedType,
    ) -> Vec<StoreTarget<'e>> {
        let PassedCall { callee, arguments } = call;
        if TypedLambda::inlinable_literal(callee).is_some() {
            return Vec::new();
        }
        let signature = self.rules.signatures().of(callee);
        let passed = CarriedStep::passed(arguments[position].borrow, carried);
        let may_store = |other: usize| {
            (signature.as_ref()).is_none_or(|known| known.may_store(position, &passed, other))
        };
        let others = (arguments.iter().enumerate())
            .filter(|(other, _)| *other != position && may_store(*other))
            .flat_map(|(_, argument)| self.changed_locals(argument));
        self.changed_callee(callee)
            .into_iter()
            .chain(others)
            .collect()
    }

    fn changed_callee<'e>(self, callee: &TypedExpr) -> Option<StoreTarget<'e>> {
        let may_change = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(_) | TypedLeaf::Rust(_)) => false,
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.may_change_elsewhere(*local, &callee.ty)
            }
            _ => true,
        };
        may_change.then_some(StoreTarget::Elsewhere)
    }

    fn changed_locals(self, argument: &TypedArgument) -> Vec<StoreTarget<'_>> {
        let held = self.rules.held_borrows();
        let writes =
            argument.borrow == Borrow::Mutable || held.may_write_through(&argument.value.ty);
        let is_changed = |ty: &Type| held.may_hold(ty) && (writes || held.may_change_inside(ty));
        let locals = MentionedLocals::of(&argument.value).into_iter();
        locals
            .filter_map(|(local, mention)| match &mention.ty {
                ty if self.may_change_elsewhere(local, ty) => Some(StoreTarget::Elsewhere),
                ty => is_changed(ty).then_some(StoreTarget::Local(local, ty)),
            })
            .collect()
    }

    fn may_change_elsewhere(self, local: BindingId, ty: &Type) -> bool {
        match ty {
            Type::Function(..) => self.rules.locals().may_be_a_changing_closure(local),
            _ => self.rules.held_borrows().may_write_through(ty),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CallStores, StoreTarget};
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::ownership::CarriedType;
    use crate::types::PassedCall;

    struct StoreFixture;

    impl StoreFixture {
        fn targets(call: &str) -> Vec<String> {
            let program = TestProgram::with_inferred_modes(
                format!(
                    "(deftype file (rust \"std::fs::File\"))
                     (deftype (cell item) (rust \"std::cell::RefCell<{{0}}>\"))
                     (def fill (rust \"{{0}}.replace({{1}})\"
                       (where ('a) (fn ((ref (cell (ref 'a file))) (ref 'a file)) (ref 'a file)))))
                     (def count-with! (rust \"count({{0}}, {{1}})\"
                       (where ('a 'b) (fn ((mut (vec (ref 'a file))) (ref 'b file)) int))))
                     (def move-all! (rust \"{{0}}.append({{1}})\"
                       (where ('a) (fn ((mut (vec (ref 'a file))) (mut (vec (ref 'a file)))) unit))))
                     (def new-cell (rust \"std::cell::RefCell::new({{0}})\"
                       (where (a) (fn (a) (cell a)))))
                     (def count-up! (rust \"count({{0}}, {{1}})\"
                       (where ('a) (fn ((mut int) (ref 'a file)) (ref 'a file)))))
                     (defn put! (kept item) (push! kept item) item)
                     (defn compare (kept item) (println (len kept)) item)
                     (type build (fn ((ref file) (ref (cell (ref file)))) int))
                     (defn build (f kept-cell)
                       (local v (vec f))
                       (local w (vec f))
                       (local n 1)
                       (local own-cell (new-cell f))
                       (local plain (fn ((h (ref file))) h))
                       (local storing (fn ((h (ref file))) (push! v h) h))
                       (local counting (fn ((count (mut int)) (h (ref file))) h))
                       (local x {call})
                       (println (len v) n)
                       1)
                     (defn main ())"
                )
                .leak(),
            );
            let plan = program.plan();
            let definition = program.definition("build");
            let rules = OwnerRules::new(program.program(), &plan, definition);
            let value = program.last_let_value("build");
            let call = PassedCall::of(value).expect("the last local's value is a call");
            (CallStores::new(&rules).targets_of(call, call.arguments.len() - 1, CarriedType::Whole))
                .into_iter()
                .map(|target| match target {
                    StoreTarget::Local(local, _) => {
                        program.program().bindings.get(local).name().to_string()
                    }
                    StoreTarget::Elsewhere => "elsewhere".to_string(),
                })
                .collect()
        }
    }

    #[test]
    fn a_call_stores_an_argument_in_the_local_that_it_changes() {
        assert_eq!(StoreFixture::targets("(put! v f)"), ["v"]);
    }

    #[test]
    fn a_call_stores_an_argument_in_a_local_that_changes_inside() {
        assert_eq!(StoreFixture::targets("(fill own-cell f)"), ["own-cell"]);
    }

    #[test]
    fn a_call_stores_nothing_in_a_local_that_holds_no_borrow() {
        assert!(StoreFixture::targets("(count-up! n f)").is_empty());
        assert!(StoreFixture::targets("(counting n f)").is_empty());
    }

    #[test]
    fn a_call_stores_no_argument_in_itself() {
        assert_eq!(StoreFixture::targets("(move-all! v w)"), ["v"]);
    }

    #[test]
    fn a_call_whose_signature_keeps_an_argument_apart_stores_nothing() {
        assert!(StoreFixture::targets("(count-with! v f)").is_empty());
    }

    #[test]
    fn a_call_stores_an_argument_elsewhere_through_a_borrow_that_changes_inside() {
        assert_eq!(StoreFixture::targets("(fill kept-cell f)"), ["elsewhere"]);
    }

    #[test]
    fn a_call_that_only_reads_its_other_arguments_stores_nothing() {
        assert!(StoreFixture::targets("(compare v f)").is_empty());
        assert!(StoreFixture::targets("(plain f)").is_empty());
    }

    #[test]
    fn a_closure_that_changes_a_captured_value_stores_its_argument_elsewhere() {
        assert_eq!(StoreFixture::targets("(storing f)"), ["elsewhere"]);
        assert_eq!(
            StoreFixture::targets("((if (> n 0) storing plain) f)"),
            ["elsewhere"]
        );
    }

    #[test]
    fn a_closure_called_in_place_stores_nothing() {
        assert!(StoreFixture::targets("((fn (kept h) (println (len kept)) h) v f)").is_empty());
    }
}
