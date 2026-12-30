use rustc_hash::{FxHashMap, FxHashSet};

use super::argument_lender::ArgumentLender;
use super::local_source::LocalSource;
use super::trait_method_callee::TraitMethodCallee;
use crate::core::{BindingId, TextOrigin};
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    Borrow, DefinitionTable, PassedCall, ReceiverKind, Type, TypedArgument, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct ArgumentLenders<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    ties: ResultTies<'p>,
}

impl<'p> ArgumentLenders<'p> {
    const RECEIVER: usize = 0;

    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            ties: ResultTies::new(program),
        }
    }

    pub(super) fn of(&self, argument: &TypedExpr) -> ArgumentLender {
        LenderSearch {
            lenders: self,
            sources: LocalSource::of_each_local_in(argument),
            followed: FxHashSet::default(),
        }
        .value(argument)
    }

    fn may_lend_from_its_text(&self, callee: &TypedExpr) -> bool {
        TraitMethodCallee::method(self.program, callee).is_none()
            && (self.definitions.called_template(callee))
                .is_some_and(|template| template.origin == TextOrigin::Written)
    }

    fn lent_positions(&self, call: PassedCall) -> Option<Vec<usize>> {
        if self.lends_only_its_receiver(call.callee) {
            return Some(vec![Self::RECEIVER]);
        }
        let ties = self.ties.of(call)?;
        let lent = (0..call.arguments.len()).filter(|position| ties.tie_at(*position).is_some());
        Some(lent.collect())
    }

    fn lends_only_its_receiver(&self, callee: &TypedExpr) -> bool {
        (callee.ty.function_result()).is_some_and(Type::is_reference)
            && self.borrows_its_receiver(callee)
    }

    fn borrows_its_receiver(&self, callee: &TypedExpr) -> bool {
        let methods = self.program.declarations.traits().methods();
        TraitMethodCallee::method(self.program, callee)
            .and_then(|method| methods.get(&method)?.receiver)
            .is_some_and(|receiver| receiver != ReceiverKind::Owned)
    }
}

struct LenderSearch<'s, 'p, 'e> {
    lenders: &'s ArgumentLenders<'p>,
    sources: FxHashMap<BindingId, LocalSource<'e>>,
    followed: FxHashSet<BindingId>,
}

impl<'e> LenderSearch<'_, '_, 'e> {
    fn value(&mut self, value: &'e TypedExpr) -> ArgumentLender {
        if !self.lenders.program.type_holds_borrow(&value.ty) {
            return ArgumentLender::Caller;
        }
        match &value.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, value),
            TypedExprKind::Borrow(_, place) => self.place(place),
            TypedExprKind::Deref(reference) => self.value(reference),
            _ => self.composed(value),
        }
    }

    fn composed(&mut self, value: &'e TypedExpr) -> ArgumentLender {
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.place(owner),
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.furthest(fields.iter().map(|(_, field)| field))
            }
            TypedExprKind::Variant(_, payloads, _) => self.furthest(payloads),
            TypedExprKind::Control(control) => self.furthest(control.results()),
            _ => self.computed(value),
        }
    }

    fn computed(&mut self, value: &'e TypedExpr) -> ArgumentLender {
        match PassedCall::of(value) {
            Some(call) => self.call(call),
            None => ArgumentLender::Argument.max(self.furthest(value.children())),
        }
    }

    fn furthest(&mut self, values: impl IntoIterator<Item = &'e TypedExpr>) -> ArgumentLender {
        (values.into_iter())
            .map(|value| self.value(value))
            .max()
            .unwrap_or(ArgumentLender::Caller)
    }

    fn leaf(&mut self, leaf: &TypedLeaf, value: &'e TypedExpr) -> ArgumentLender {
        match leaf {
            TypedLeaf::Local(local) => self.local(*local),
            _ if self.lenders.may_lend_from_its_text(value) => ArgumentLender::Unknown,
            _ => ArgumentLender::Caller,
        }
    }

    fn local(&mut self, local: BindingId) -> ArgumentLender {
        match self.sources.get(&local).copied() {
            Some(source) if self.followed.insert(local) => match source {
                LocalSource::Bound(value) => self.value(value),
                LocalSource::Matched(scrutinee) => self.place(scrutinee),
            },
            _ => ArgumentLender::Caller,
        }
    }

    fn place(&mut self, place: &'e TypedExpr) -> ArgumentLender {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
            | TypedExprKind::Deref(owner) => self.place(owner),
            _ if place.ty.is_reference() => self.value(place),
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if !self.sources.contains_key(local) => {
                ArgumentLender::Caller
            }
            _ => ArgumentLender::Argument.max(self.value(place)),
        }
    }

    fn call(&mut self, call: PassedCall<'e>) -> ArgumentLender {
        if self.lenders.may_lend_from_its_text(call.callee) {
            return ArgumentLender::Unknown;
        }
        match self.lenders.lent_positions(call) {
            Some(lent) => self.furthest_argument(lent.iter().map(|lent| &call.arguments[*lent])),
            None => self.untraced_call(call),
        }
    }

    fn untraced_call(&mut self, call: PassedCall<'e>) -> ArgumentLender {
        match self.furthest_argument(call.arguments) {
            ArgumentLender::Caller => ArgumentLender::Caller,
            _ => ArgumentLender::Unknown,
        }
    }

    fn furthest_argument(
        &mut self,
        arguments: impl IntoIterator<Item = &'e TypedArgument>,
    ) -> ArgumentLender {
        (arguments.into_iter())
            .map(|argument| self.argument(argument))
            .max()
            .unwrap_or(ArgumentLender::Caller)
    }

    fn argument(&mut self, argument: &'e TypedArgument) -> ArgumentLender {
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.place(&argument.value),
            _ => self.value(&argument.value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentLenders;
    use crate::ownership::OwnershipChecker;
    use crate::ownership::block_calls::argument_lender::ArgumentLender;
    use crate::typed_fixtures::TypedSource;
    use crate::types::{InstantiationReport, ProgramDefinitions, TypedExpr, TypedProgram};

    struct LentArgument;

    impl LentArgument {
        const DEFINITIONS: &'static str = r#"
(defstruct lease :of (ref (vec int)))
(defstruct duo :a (vec int) :b (vec int))
(type leased (fn ((ref (vec int))) lease))
(defn leased (xs) (->lease :of xs))
(type hold! (where ('a) (fn ((mut 'a (vec int)) (ref lease)) (mut 'a (vec int)))))
(defn hold! (xs l) (push! xs (len (:of l))) xs)
(type keep! (where ('a) (fn ((mut 'a (vec int)) (ref 'a lease)) (mut 'a (vec int)))))
(defn keep! (xs l) (push! xs (len (:of l))) xs)
(type pick (fn ((ref duo)) (ref (vec int))))
(defn pick (d) (ref (:a d)))
(type made (fn (int) duo))
(defn made (n) (->duo (vec n) (vec n)))
(deftrait holding
  (hold-self! (fn ((mut self) (ref lease)) (mut (vec int))))
  (into-lease (fn (self (ref (vec int))) lease)))
(impl holding (vec int)
  (hold-self! (xs l) (push! xs (len (:of l))) xs)
  (into-lease (_ ys) (->lease :of ys)))
(def scratch (rust "vec![{0}].as_mut()" (fn (int) (mut (vec int)))))
(def fixed (rust "&[1_i64][..]" (ref (slice int))))
"#;

        fn lender(value: &str) -> ArgumentLender {
            let source = format!(
                "{}\n(defn main ()\n  (local xs (vec 1))\n  (local zs (vec 1))\n  (local d (made 1))\n  (local value {value})\n  (println \"done\"))",
                Self::DEFINITIONS,
            );
            let mut program = TypedSource::expand(&source).typed();
            OwnershipChecker::waived(&mut program, &InstantiationReport::default());
            ArgumentLenders::new(&program).of(Self::bound_to_value(&program))
        }

        fn bound_to_value(program: &TypedProgram) -> &TypedExpr {
            (ProgramDefinitions::new(program).judged_of_user())
                .flat_map(|definition| definition.value.let_bindings())
                .find(|(binder, _)| program.bindings.get(binder.binding).name() == "value")
                .map(|(_, bound)| bound)
                .expect("the program binds the value")
        }

        fn assert_each(expected: ArgumentLender, values: &[&str]) {
            for value in values {
                assert_eq!(Self::lender(value), expected, "{value}");
            }
        }
    }

    #[test]
    fn the_caller_lends_what_the_result_borrows_past_a_temporary() {
        LentArgument::assert_each(
            ArgumentLender::Caller,
            &[
                "(len xs)",
                "(mut xs)",
                "(ref (:a d))",
                "(pick (ref d))",
                "(leased (ref zs))",
                "(->lease :of (ref zs))",
                "(some (ref zs))",
                "(hold! (mut xs) (ref (leased (ref zs))))",
                "(hold-self! (mut xs) (ref (leased (ref zs))))",
                "(if (> (len zs) 1) (hold! (mut xs) (ref (leased (ref zs)))) (mut xs))",
                "(do (local l (leased (ref zs))) (local held (hold! (mut xs) (ref l))) held)",
                "(match (ref zs) (z (leased z)))",
                "(ref (deref (at xs 0)))",
                "((fn ((ys (ref (vec int)))) ys) (ref zs))",
                "(do (local r (ref zs)) (deref (ref r)))",
            ],
        );
    }

    #[test]
    fn the_argument_lends_a_temporary_or_a_local_that_the_result_borrows() {
        LentArgument::assert_each(
            ArgumentLender::Argument,
            &[
                "(keep! (mut xs) (ref (leased (ref zs))))",
                "(pick (ref (made 1)))",
                "(ref (:a (made 1)))",
                "(match (ref (made 1)) (made-duo (pick made-duo)))",
                "(match (made 1) (made-duo (pick (ref made-duo))))",
                "(:of (leased (ref zs)))",
                "(pick (made 1))",
                "(->lease :of (pick (ref (made 1))))",
                "(some (pick (ref (made 1))))",
                "(do (local r (pick (ref (made 1)))) (deref (ref r)))",
                "(assoc (leased (ref xs)) :of (ref zs))",
            ],
        );
    }

    #[test]
    fn a_rust_template_of_the_program_may_lend_what_nobody_sees() {
        LentArgument::assert_each(
            ArgumentLender::Unknown,
            &[
                "(scratch 1)",
                "fixed",
                "(hold! (scratch 1) (ref (leased (ref zs))))",
                "(do (local held (scratch 1)) held)",
            ],
        );
    }

    #[test]
    fn a_call_of_a_literal_may_lend_a_temporary_that_it_takes() {
        LentArgument::assert_each(
            ArgumentLender::Unknown,
            &["((fn ((l (ref lease))) (:of l)) (ref (leased (ref zs))))"],
        );
    }
}
