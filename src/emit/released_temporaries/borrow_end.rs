pub enum BorrowEnd {
    InPlace,
    WithinForm(usize),
    BeyondTheValue,
}

#[cfg(test)]
mod tests {
    use super::BorrowEnd;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::released_temporaries::bound_names::BoundNames;
    use crate::emit::released_temporaries::released_temporary::ReleasedTemporary;
    use crate::emit::test_program::TestProgram;

    struct EndFixture;

    impl EndFixture {
        const SOURCE: &'static str = "
            (deftype file (rust \"std::fs::File\"))
            (def make-file (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type make-text (fn () string))
            (defn make-text () (str \"a\"))
            (type peek (where (t) (fn ((ref t)) (ref t))))
            (defn peek (f) f)
            (type pick (where (t 'a 'b) (fn ((ref 'a t) (ref 'b str)) (ref 'b str))))
            (defn pick (f text) text)
            (defn file-branch (flag)
              (local x (pick (if flag (peek (make-file)) (peek (make-file))) \"s\")) (len x))
            (defn text-branch (flag)
              (local x (pick (if flag (peek (make-text)) (peek (make-text))) \"s\")) (len x))
            (defn returned (flag)
              (local x (if flag (peek (make-file)) (peek (make-file)))) (println (free x)) 1)
            (type free (fn ((ref file)) int))
            (defn free (f) 1)
            (defn main ())";

        fn end(
            function: &str,
            temporary: &str,
            names: BoundNames<'static, 'static>,
        ) -> Option<usize> {
            let program = Box::leak(Box::new(TestProgram::with_inferred_modes(Self::SOURCE)));
            let plan = Box::leak(Box::new(program.plan()));
            let rules = Box::leak(Box::new(OwnerRules::new(
                program.program(),
                plan,
                program.definition(function),
            )));
            let path = program.path_to(program.last_let_value(function), temporary);
            let released = ReleasedTemporary::new(rules, names);
            match released.of_an_escaping_borrow().borrow_end(&path) {
                BorrowEnd::WithinForm(form) => Some(form),
                BorrowEnd::InPlace | BorrowEnd::BeyondTheValue => None,
            }
        }
    }

    #[test]
    fn a_branch_that_a_call_leaves_out_ends_at_the_call() {
        let end = EndFixture::end("file-branch", "(make-file)", BoundNames::AlwaysUsed);
        assert_eq!(end, Some(0));
    }

    #[test]
    fn the_tail_of_a_block_needs_no_block_of_its_own() {
        let end = EndFixture::end("file-branch", "(make-file)", BoundNames::EndOfBlock);
        assert_eq!(end, None);
    }

    #[test]
    fn a_plain_temporary_gets_no_block() {
        let end = EndFixture::end("text-branch", "(make-text)", BoundNames::AlwaysUsed);
        assert_eq!(end, None);
    }

    #[test]
    fn a_borrow_that_the_value_returns_ends_in_no_form() {
        let end = EndFixture::end("returned", "(make-file)", BoundNames::AlwaysUsed);
        assert_eq!(end, None);
    }
}
