use super::borrow_holding_types::BorrowHoldingTypes;
use crate::core::TupleTemplate;
use crate::types::{
    Borrow, ClauseChoice, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch,
    TypedProgram, TypedStructExpr,
};

pub struct MatchedTemporaries<'r> {
    program: &'r TypedProgram,
    borrow_holding: &'r BorrowHoldingTypes<'r>,
}

impl<'r> MatchedTemporaries<'r> {
    pub fn new(program: &'r TypedProgram, borrow_holding: &'r BorrowHoldingTypes<'r>) -> Self {
        Self {
            program,
            borrow_holding,
        }
    }

    pub fn may_be_lent_to_the_name_of(&self, matched: &TypedMatch) -> bool {
        matched.sole_name().is_some() && !self.are_absent_from(&matched.value)
    }

    fn are_absent_from(&self, value: &TypedExpr) -> bool {
        !self.borrow_holding.include(&value.ty)
            || match self.viewed_by(value) {
                Some(viewed) => self.are_absent_from_a_view_of(viewed),
                None => self.are_absent_from_borrows_in(value),
            }
    }

    fn are_absent_from_borrows_in(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(_) => !self.program.templates.borrows.is_template(value),
            TypedExprKind::Borrow(_, lent) => self.outlives_the_match(lent),
            TypedExprKind::Variant(_, parts, _) => self.are_absent_from_each(parts),
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.are_absent_from_each(fields.iter().map(|(_, part)| part))
            }
            TypedExprKind::Call(callee, arguments) => self.are_absent_from_tuple(callee, arguments),
            TypedExprKind::Control(control) => self.are_absent_from_each(control.results()),
            _ => value.is_place(),
        }
    }

    fn viewed_by<'e>(&self, value: &'e TypedExpr) -> Option<&'e TypedArgument> {
        let TypedExprKind::Call(callee, arguments) = &value.kind else {
            return None;
        };
        let (TypedExprKind::Leaf(TypedLeaf::Rust(template)), [viewed]) =
            (&callee.kind, arguments.as_slice())
        else {
            return None;
        };
        let views = self.program.declarations.types().text_views();
        (views.rows_of(template).next()).map(|_| viewed)
    }

    fn are_absent_from_a_view_of(&self, viewed: &TypedArgument) -> bool {
        match viewed.borrow {
            Borrow::Shared => self.outlives_the_match(&viewed.value),
            _ => self.are_absent_from(&viewed.value),
        }
    }

    fn are_absent_from_each<'e>(&self, parts: impl IntoIterator<Item = &'e TypedExpr>) -> bool {
        parts.into_iter().all(|part| self.are_absent_from(part))
    }

    fn are_absent_from_tuple(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> bool {
        self.builds_a_tuple(callee) && self.are_absent_from_arguments(arguments)
    }

    fn builds_a_tuple(&self, callee: &TypedExpr) -> bool {
        ClauseChoice::new(self.program).read_selected_template(callee, false, |template| {
            (template.operation().expression()).is_ok_and(TupleTemplate::places_only_arguments)
        })
    }

    fn are_absent_from_arguments(&self, arguments: &[TypedArgument]) -> bool {
        arguments.iter().all(|argument| {
            !matches!(argument.borrow, Borrow::Shared | Borrow::Mutable)
                && self.are_absent_from(&argument.value)
        })
    }

    fn outlives_the_match(&self, lent: &TypedExpr) -> bool {
        match &lent.kind {
            TypedExprKind::Leaf(_) => !self.program.templates.borrows.is_template(lent),
            TypedExprKind::Deref(reference) => self.outlives_the_match(reference),
            _ => lent.is_place(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BorrowHoldingTypes, MatchedTemporaries};
    use crate::ownership::OwnershipChecker;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::{Borrow, InstantiationReport, TypedArgument};

    struct LentToAName;

    impl LentToAName {
        const DECLARATIONS: &str = r#"
            (defstruct noisy :name string)
            (impl destructor noisy (drop (self) (println (:name self))))
            (defstruct (holder a) :part a :words (vec string))
            (defstruct numbered :id int)
            (defstruct label :title (ref str))
            (def origin (->numbered :id 1))
            (def greeting (rust "String::from(\"hey\")" string))
            (def lent-greeting (rust "&String::from(\"hey\")" (ref string)))
            (def limit (rust "5" int))
            (def lent (rust "&{0}" (where ('a) (fn (int) (ref 'a int)))))
            (def rest (rust "&{0}[1..]"
              (where ('a) (fn ((ref 'a (vec int))) (ref 'a (slice int))))))
            (def beside-one (rust "({&0}, 1)" (where ('a) (fn ((vec int)) (pair (ref 'a (vec int)) int)))))
            (def lent-beside (rust "({0}, {1})"
              (where ('a) (fn ((ref 'a (vec int)) int) (pair (ref 'a (vec int)) int)))))
            (defn name-of ((n (ref noisy))) (as-str (:name n)))
            (defn cut (s) (subs s 0 1))"#;

        fn keeps_the_name(part: &str) -> bool {
            Self::keeps(&format!(
                "(match (->holder :part {part} :words (vec (str \"a\"))) (w (cut (as-str (at (:words w) 0)))))"
            ))
        }

        fn keeps(value: &str) -> bool {
            let mut fixture = TypedProgramFixture::new(&format!(
                "{} (defn main ()
                      (local owned (str \"o\"))
                      (local numbers (vec 1 2))
                      (local held (->numbered :id 1))
                      (local lender (ref held))
                      (local tag (->label :title \"t\"))
                      (local shown {value})
                      (prn shown owned numbers (:id held) (:id lender) (:title tag)))",
                Self::DECLARATIONS
            ));
            let program = fixture.program_mut();
            OwnershipChecker::waived(program, &InstantiationReport::default());
            !program.ownership.lasting_lenders.arm_binders.is_empty()
        }
    }

    #[test]
    fn a_name_whose_value_lends_a_temporary_is_not_kept() {
        for part in [
            "(ref (vec 1))",
            "(ref (+ 1 2))",
            "(ref (:id origin))",
            "(as-str (str \"b\"))",
            "(ref (ref (vec 1)))",
            "(some (ref (vec 1)))",
            "(ref (->noisy :name (str \"b\")))",
            "(name-of (->noisy :name (str \"b\")))",
            "(as-str (:name (ref (ref (->noisy :name (str \"b\"))))))",
        ] {
            assert!(!LentToAName::keeps_the_name(part), "{part}");
        }
    }

    #[test]
    fn a_name_whose_value_holds_a_template_or_a_call_is_not_kept() {
        for part in [
            "(ref greeting)",
            "lent-greeting",
            "(rust \"&5\" (ref int))",
            "(ref (rust \"5\" int))",
            "(ref limit)",
            "(lent 4)",
            "(ref (deref (lent 4)))",
            "(rest (ref numbers))",
            "(vec \"b\")",
            "(pair (ref greeting) 1)",
            "(pair 1 (ref (vec 1)))",
            "(beside-one (vec 1))",
            "(lent-beside (vec 1) 1)",
            "(assoc tag :title \"b\")",
        ] {
            assert!(!LentToAName::keeps_the_name(part), "{part}");
        }
    }

    #[test]
    fn a_name_whose_value_holds_a_template_in_one_branch_is_not_kept() {
        for part in [
            "(if true (ref greeting) (ref owned))",
            "(if true (ref owned) (ref greeting))",
            "(do (println \"d\") (ref greeting))",
            "(match 1 (1 (ref owned)) (_ (ref greeting)))",
        ] {
            assert!(!LentToAName::keeps_the_name(part), "{part}");
        }
    }

    #[test]
    fn a_name_whose_value_borrows_no_temporary_is_kept() {
        for part in [
            "1",
            "(ref 1)",
            "\"b\"",
            "(some \"b\")",
            "(ref owned)",
            "(ref (:id held))",
            "(:title tag)",
            "(ref (deref lender))",
            "(pair (ref owned) \"b\")",
            "(->holder :part \"b\" :words (vec (str \"b\")))",
        ] {
            assert!(LentToAName::keeps_the_name(part), "{part}");
        }
    }

    #[test]
    fn a_name_whose_value_borrows_no_temporary_in_any_branch_is_kept() {
        for part in [
            "(if true (ref owned) (ref owned))",
            "(do (println \"d\") (ref owned))",
            "(match 1 (1 (ref owned)) (_ (ref owned)))",
        ] {
            assert!(LentToAName::keeps_the_name(part), "{part}");
        }
    }

    #[test]
    fn a_part_that_holds_no_borrow_lends_no_temporary() {
        assert!(LentToAName::keeps_the_name(
            "(len (name-of (->noisy :name (str \"b\"))))"
        ));
    }

    #[test]
    fn a_name_inside_a_pattern_is_kept_beside_a_temporary() {
        let value = "(match (pair (ref (->noisy :name (str \"b\"))) (vec (str \"a\"))) ((pair _ w) (cut (at w 0))))";
        assert!(LentToAName::keeps(value));
    }

    #[test]
    fn a_view_of_a_place_lends_no_temporary_and_a_view_of_a_call_lends_one() {
        for (value, is_absent) in [("owned", true), ("(str \"b\")", false)] {
            let fixture = TypedProgramFixture::new(&format!(
                "(defn main () (local owned (str \"o\")) (local viewed {value}) (println 1))"
            ));
            let holding = BorrowHoldingTypes::new(fixture.program());
            let viewed = TypedArgument {
                value: fixture.last_let_value("main").clone(),
                borrow: Borrow::Shared,
            };
            assert_eq!(
                MatchedTemporaries::new(fixture.program(), &holding)
                    .are_absent_from_a_view_of(&viewed),
                is_absent
            );
        }
    }
}
