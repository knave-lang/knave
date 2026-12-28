use crate::emit::owner_rules::OwnerRules;
use crate::emit::template_call_layouts::TemplateCallLayouts;
use crate::types::{DeclaredTypes, PassedCall, Type, TypedExpr, TypedExprKind, Unborrowed};

#[derive(Clone, Copy)]
pub struct MethodReceivers<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> MethodReceivers<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn is_copied_out_of_a_borrow(path: &[&TypedExpr]) -> bool {
        (path.iter()).any(|form| matches!(form.kind, TypedExprKind::Deref(_)))
    }

    pub fn may_give_an_owned_value_along(self, path: &[&TypedExpr]) -> bool {
        let Some((value, forms)) = path.split_last() else {
            return false;
        };
        forms.iter().any(|form| self.may_own_the_result_of(form)) || self.build(value)
    }

    fn build(self, value: &TypedExpr) -> bool {
        self.may_own_the_result_of(value)
            || value.children().into_iter().any(|part| self.build(part))
    }

    fn may_own_the_result_of(self, form: &TypedExpr) -> bool {
        PassedCall::of(form).is_some_and(|call| {
            (TemplateCallLayouts::new(self.rules.plan()).layout_of(form))
                .method_receiver()
                .is_some_and(|receiver| self.names_a_borrow_for_an_owned_value(call, receiver))
        })
    }

    fn names_a_borrow_for_an_owned_value(self, call: PassedCall<'_>, receiver: usize) -> bool {
        (self.rules.signatures().of(call.callee)).is_some_and(|signature| {
            let shape = signature.shape();
            (shape.parameters.get(receiver)).is_some_and(|parameter| {
                Self::is_a_borrow_of_a_borrow(parameter)
                    || self.borrow_the_same_owned_type(parameter, &shape.result)
            })
        })
    }

    fn is_a_borrow_of_a_borrow(parameter: &Type) -> bool {
        matches!(parameter, Type::Ref(_, place) if matches!(**place, Type::Ref(..)))
    }

    fn borrow_the_same_owned_type(self, parameter: &Type, result: &Type) -> bool {
        let referent = Unborrowed::of(parameter);
        parameter.is_reference()
            && result.is_reference()
            && referent == Unborrowed::of(result)
            && !self.is_held_as_view(referent)
    }

    fn is_held_as_view(self, referent: &Type) -> bool {
        let types = self.rules.program().declarations.types();
        DeclaredTypes::new(types).is_held_as_view(referent)
    }
}

#[cfg(test)]
mod tests {
    use super::MethodReceivers;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::types::TypedExpr;

    struct MethodFixture {
        program: TestProgram,
    }

    impl MethodFixture {
        const TEMPORARY: &'static str = "(make-file)";
        const TEXT: &'static str = "(make-text)";
        const SOURCE: &'static str = "
            (deftype file (rust \"std::fs::File\"))
            (def make-file (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type make-text (fn () string))
            (defn make-text () (str \"a\"))
            (type peek (fn ((ref file)) (ref file)))
            (defn peek (f) f)
            (defstruct opened :file (ref file))
            (type file-of (fn ((ref opened)) (ref file)))
            (defn file-of (o) (:file o))
            (def by-two-borrows (rust \"{0}.clone()\"
              (where ('l a) (fn ((ref 'l (ref 'l a))) (ref 'l a)))))
            (def by-one-borrow (rust \"{0}.clone()\"
              (where ('l a) (fn ((ref 'l a)) (ref 'l a)))))
            (def by-text (rust \"{0}.trim()\" (fn ((ref str)) (ref str))))
            (def by-another-type (rust \"{0}.metadata()\" (fn ((ref file)) (ref string))))
            (def by-two-borrows-of-another-type (rust \"{0}.as_ref()\"
              (where ('l) (fn ((ref 'l (ref 'l file))) (ref 'l string)))))
            (def by-size (rust \"{0}.size()\" (fn ((ref file)) file)))
            (def by-value (rust \"{0}.reopen()\" (fn (file) (ref file))))
            (def by-function (rust \"copy({0})\"
              (where ('l a) (fn ((ref 'l (ref 'l a))) (ref 'l a)))))
            (defn two-borrows ()
              (local x (peek (by-two-borrows (ref (ref (make-file)))))) 1)
            (defn two-borrows-of-another-type ()
              (local x (by-two-borrows-of-another-type (ref (ref (make-file))))) 1)
            (defn one-borrow () (local x (peek (by-one-borrow (ref (make-file))))) 1)
            (defn inside-a-struct ()
              (local x (file-of (ref (->opened :file (by-two-borrows (ref (peek (make-file)))))))) 1)
            (defn text () (local x (by-text (as-str (make-text)))) 1)
            (defn another-type () (local x (by-another-type (ref (make-file)))) 1)
            (defn owned-result () (local x (by-size (ref (make-file)))) 1)
            (defn owned-parameter () (local x (by-value (make-file))) 1)
            (defn function () (local x (peek (by-function (ref (ref (make-file)))))) 1)
            (defn copied () (local x (peek (deref (ref (by-two-borrows (ref (ref (make-file)))))))) 1)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::with_inferred_modes(Self::SOURCE),
            }
        }

        fn may_give_an_owned_value(&self, function: &str, temporary: &str) -> bool {
            self.with_path(function, temporary, |receivers, path| {
                receivers.may_give_an_owned_value_along(path)
            })
        }

        fn is_copied_out(&self, function: &str) -> bool {
            self.with_path(function, Self::TEMPORARY, |_, path| {
                MethodReceivers::is_copied_out_of_a_borrow(path)
            })
        }

        fn with_path(
            &self,
            function: &str,
            temporary: &str,
            judge: impl FnOnce(MethodReceivers<'_, '_>, &[&TypedExpr]) -> bool,
        ) -> bool {
            let value = self.program.last_let_value(function);
            let path = self.program.path_to(value, temporary);
            assert!(!path.is_empty(), "{function} holds {temporary}");
            let plan = self.program.plan();
            let rules = OwnerRules::new(self.program.program(), &plan, value);
            judge(MethodReceivers::new(&rules), &path)
        }
    }

    #[test]
    fn a_method_whose_type_hides_a_borrow_may_give_an_owned_value() {
        let fixture = MethodFixture::new();
        for function in [
            "two-borrows",
            "two-borrows-of-another-type",
            "one-borrow",
            "inside-a-struct",
        ] {
            assert!(
                fixture.may_give_an_owned_value(function, MethodFixture::TEMPORARY),
                "{function}"
            );
        }
    }

    #[test]
    fn a_value_built_from_the_result_of_a_method_may_hold_an_owned_value() {
        let built = "(->opened :file (by-two-borrows (ref (peek (make-file)))))";
        assert!(MethodFixture::new().may_give_an_owned_value("inside-a-struct", built));
    }

    #[test]
    fn a_method_on_text_gives_a_borrow() {
        let fixture = MethodFixture::new();
        assert!(!fixture.may_give_an_owned_value("text", MethodFixture::TEXT));
    }

    #[test]
    fn a_call_whose_type_says_what_it_gives_is_no_guess() {
        let fixture = MethodFixture::new();
        for function in [
            "another-type",
            "owned-result",
            "owned-parameter",
            "function",
        ] {
            assert!(
                !fixture.may_give_an_owned_value(function, MethodFixture::TEMPORARY),
                "{function}"
            );
        }
    }

    #[test]
    fn only_a_deref_on_the_way_copies_the_result_out() {
        let fixture = MethodFixture::new();
        assert!(fixture.is_copied_out("copied"));
        assert!(!fixture.is_copied_out("two-borrows"));
    }
}
