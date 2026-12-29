use std::borrow::Cow;

use super::declared_locals::DeclaredLocals;
use super::emitted_value::EmittedValue;
use super::followed_borrows::BorrowReach;
use super::kept_binder::KeptBinder;
use super::kept_binders::KeptBinders;
use super::lent_locals::LentLocals;
use super::lift_placement::LiftPlacement;
use super::lift_plan::LiftPlan;
use super::lifted_temporaries::LiftedTemporaries;
use super::lifted_temporary::LiftedTemporary;
use super::lifted_value::LiftedValue;
use super::owner_rules::OwnerRules;
use super::released_temporaries::{BlockLocal, BoundNames};
use super::released_temporaries::{CertainNames, FoundTemporaries, KeptBlock, TemporarySearch};
use super::written_type_call::WrittenTypeCall;
use crate::ownership::CarriedType;
use crate::types::{TypedBinder, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind};

pub struct LentTemporaries<'r, 'p, 'n> {
    rules: &'r OwnerRules<'p>,
    owner_names: &'n mut dyn FnMut(&str) -> String,
    declared: DeclaredLocals,
}

impl<'r, 'p, 'n> LentTemporaries<'r, 'p, 'n> {
    pub fn new(rules: &'r OwnerRules<'p>, owner_names: &'n mut dyn FnMut(&str) -> String) -> Self {
        Self {
            rules,
            owner_names,
            declared: DeclaredLocals::default(),
        }
    }

    pub fn after_declaring(self, declared: DeclaredLocals) -> Self {
        Self { declared, ..self }
    }

    pub fn lift<'v, T: EmittedValue>(
        mut self,
        value: &'v T,
        names: BoundNames<'r, 'p>,
    ) -> LiftedValue<'v, T> {
        if matches!(value.expression().kind, TypedExprKind::Leaf(_)) {
            return LiftedValue::unlifted(value);
        }
        let (declarations, kept_value) = self.kept_block(value, names);
        for local in declarations.iter().filter_map(LiftedTemporary::local) {
            self.declared.declare(local);
        }
        let expression = kept_value.map_or(Cow::Borrowed(value.expression()), Cow::Owned);
        let (expression, lifts) = self.placed(value, expression, names);
        let plan = LiftPlan::of(self.kept_binders(&expression), lifts);
        if plan.is_none() && matches!(expression, Cow::Borrowed(_)) {
            return LiftedValue::unlifted(value);
        }
        let mut rewritten = expression.into_owned();
        let mut temporaries = LiftedTemporaries::default();
        for declaration in declarations {
            temporaries.declare(declaration);
        }
        if let Some(plan) = plan {
            plan.take(&mut rewritten, self.owner_names, &mut temporaries);
        }
        LiftedValue::new(temporaries, Cow::Owned(value.with_expression(rewritten)))
    }

    fn kept_binders(&self, value: &TypedExpr) -> Vec<KeptBinder> {
        KeptBinders::new(self.rules.program(), self.rules.plan()).of(value, &self.declared)
    }

    fn placed<'e, T: EmittedValue>(
        &self,
        value: &T,
        mut expression: Cow<'e, TypedExpr>,
        names: BoundNames<'r, 'p>,
    ) -> (Cow<'e, TypedExpr>, Vec<Box<dyn LiftPlacement>>) {
        let mut found = self.found_in(value, &expression, names);
        if !found.meets_a_temporary {
            return (expression, found.lifts);
        }
        let certain_names = CertainNames::new(self.rules);
        let Some(names) = certain_names.that_give_owners_to(&expression, names) else {
            return (expression, Vec::new());
        };
        if names.keep_each_temporary() {
            found = self.found_in(value, &expression, names);
        }
        while !found.enclosed.are_empty() {
            found.enclosed.enclose_in(expression.to_mut());
            found = self.found_in(value, &expression, names);
        }
        (expression, found.lifts)
    }

    fn found_in<T: EmittedValue>(
        &self,
        value: &T,
        expression: &TypedExpr,
        names: BoundNames<'r, 'p>,
    ) -> FoundTemporaries {
        let search = TemporarySearch::new(self.rules, names);
        if value.outlives_its_statement() {
            search.of_bound_value(expression)
        } else {
            search.of_statement(expression)
        }
    }

    fn kept_block<T: EmittedValue>(
        &mut self,
        value: &T,
        names: BoundNames<'r, 'p>,
    ) -> (Vec<LiftedTemporary>, Option<TypedExpr>) {
        let kept = value
            .outlives_its_statement()
            .then(|| self.keep_block_owners(value.expression(), names))
            .flatten();
        let value = value.expression();
        match kept {
            Some(kept) => {
                let (declarations, block) = kept.into_parts(value);
                (declarations, Some(block))
            }
            None => (Vec::new(), None),
        }
    }

    fn keep_block_owners(
        &mut self,
        value: &TypedExpr,
        names: BoundNames<'r, 'p>,
    ) -> Option<KeptBlock> {
        let TypedExprKind::Control(TypedControl::Block(block)) = &value.kind else {
            return None;
        };
        let is_emitted_alone = WrittenTypeCall::of_rules(self.rules).emits_alone(value);
        if is_emitted_alone || !self.rules.program().type_holds_borrow(&value.ty) {
            return None;
        }
        let reach = BorrowReach::of(self.rules, value, block);
        let lent = if names.keep_inside(CarriedType::Whole) {
            LentLocals::default()
        } else {
            LentLocals::of(self.rules, block, &reach)
        };
        let lifted: Vec<_> = block
            .items
            .iter()
            .map(|item| {
                self.lift_local(item, |binder| {
                    let local = BlockLocal {
                        binder,
                        reach: &reach,
                        block_names: &names,
                    };
                    Self::inner_names(local, &lent)
                })
            })
            .collect();
        if lent.is_empty() && lifted.iter().flatten().all(LiftedValue::lifts_nothing) {
            return None;
        }
        let mut kept = KeptBlock::new(lent);
        for (item, local) in block.items.iter().zip(lifted) {
            kept.keep(item, local);
        }
        Some(kept)
    }

    fn inner_names<'b>(local: BlockLocal<'b, 'p>, lent: &LentLocals) -> BoundNames<'b, 'p> {
        if local.block_names.keep_each_temporary() {
            BoundNames::KeptWithEachTemporary
        } else if lent.lends(local.binder.binding) {
            BoundNames::AlwaysUsed
        } else {
            BoundNames::InBlock(local)
        }
    }

    fn lift_local<'b, 'l>(
        &mut self,
        item: &'b TypedBodyItem,
        names_of: impl FnOnce(&'b TypedBinder) -> BoundNames<'l, 'p>,
    ) -> Option<LiftedValue<'b, TypedExpr>>
    where
        'r: 'l,
    {
        let TypedBodyItem::Let(binder, value) = item else {
            return None;
        };
        let names = names_of(binder);
        let nested = LentTemporaries::new(self.rules, &mut *self.owner_names);
        Some(
            nested
                .after_declaring(self.declared.clone())
                .lift(value, names),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::LentTemporaries;
    use crate::emit::assigned_in_place::AssignedInPlace;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::plan::EmitPlan;
    use crate::emit::released_temporaries::BoundNames;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

    struct LiftFixture {
        program: TestProgram,
    }

    impl LiftFixture {
        const SOURCE: &str = "
            (defstruct label :text (ref str))
            (defstruct page :title string)
            (type first-letter (fn ((ref str)) (ref str)))
            (defn first-letter (text) (subs text 0 1))
            (type title-of (fn ((ref page)) (ref str)))
            (defn title-of (page) (as-str (:title page)))
            (type announced (fn ((ref str)) string))
            (defn announced (text) (str text))
            (type prefix (fn (int (ref str)) (ref str)))
            (defn prefix (size text) (subs text 0 size))
            (defn as-str-argument (name)
              (local letter (first-letter (as-str (str name \"-a\"))))
              (len letter))
            (defn owned-result (name)
              (local size (len (as-str (str name \"-b\"))))
              size)
            (defn borrowed-place (name)
              (local owned (str name \"-c\"))
              (local letter (first-letter (as-str owned)))
              (len letter))
            (defn written-borrow (name)
              (local text (ref (str name \"-d\")))
              (len text))
            (defn written-borrow-argument (name)
              (local letter (title-of (ref (->page :title (str name \"-e\")))))
              (len letter))
            (defn borrowed-argument (name)
              (local letter (title-of (->page :title (str name \"-f\"))))
              (len letter))
            (defn struct-field (name)
              (local tag (->label :text (as-str (str name \"-g\"))))
              (len (:text tag)))
            (defn variant-payload (name)
              (local found (some (as-str (str name \"-h\"))))
              (len (unwrap found)))
            (defn earlier-argument ()
              (local shown (prefix (len (announced \"first\")) (as-str (announced \"second\"))))
              (len shown))
            (defn earlier-place (size)
              (local shown (prefix size (as-str (announced \"third\"))))
              (len shown))
            (defstruct shelf :page (ref page))
            (defn struct-written-borrow (name)
              (local held (->shelf :page (ref (->page :title (str name \"-j\")))))
              (len (:title (:page held))))
            (defn variant-written-borrow (name)
              (local found (some (ref (->page :title (str name \"-k\")))))
              (len (:title (unwrap found))))
            (type checked (fn ((ref str)) (result (ref str) io-error)))
            (defn checked (text) (ok text))
            (defn tried (name)
              (local letter (try (checked (as-str (str name \"-i\")))))
              (ok (len letter)))
            (type outer (fn (int (ref str) (ref str)) (ref str)))
            (defn outer (size first second) (subs first 0 (min size (len second))))
            (type cut (fn ((ref str) int) (ref str)))
            (defn cut (text size) (subs text 0 size))
            (defn nested-earlier ()
              (local shown
                (outer (len (announced \"a\"))
                       (cut (as-str (announced \"c\")) (len (announced \"d\")))
                       (as-str (announced \"e\"))))
              (len shown))
            (type triple (fn (int int (ref str)) (ref str)))
            (defn triple (low high text) (subs text low high))
            (defn two-earlier ()
              (local shown (triple (len (announced \"a\")) (len (announced \"b\")) (as-str (announced \"c\"))))
              (len shown))
            (type field-letter (fn ((ref page)) (ref str)))
            (defn field-letter (page)
              (local letter (first-letter (as-str (:title page))))
              letter)
            (type page-prefix (fn ((ref page) (ref str)) (ref str)))
            (defn page-prefix (page text) (subs text 0 (len (:title page))))
            (defn borrowed-local (name)
              (local page (->page :title (str name)))
              (local shown (page-prefix (ref page) (as-str (announced \"x\"))))
              (len shown))
            (defn two-written-borrows (name)
              (local shown
                (page-prefix (ref (->page :title (str name))) (as-str (announced \"y\"))))
              (len shown))
            (defstruct card :page (ref page) :text (ref str))
            (defn extended-earlier (name)
              (local held
                (->card :page (ref (->page :title (str name))) :text (as-str (announced \"z\"))))
              (len (:text held)))
            (defn owned-field (name)
              (local page (->page :title (str name)))
              (local letter (first-letter (as-str (:title page))))
              (len letter))
            (type label-text (fn ((ref label)) (ref str)))
            (defn label-text (tag) (:text tag))
            (defn lent-inside-lifted (name)
              (local text (label-text (ref (->label :text (as-str (str name \"-l\"))))))
              (len text))
            (defn written-borrow-of-struct (name)
              (local tag (ref (->label :text (as-str (str name \"-m\")))))
              (len (:text tag)))
            (defstruct folder :page page)
            (defn lent-field (name)
              (local folder (->folder :page (->page :title (str name))))
              (local text (title-of (ref (:page folder))))
              (len text))
            (type label-beside (fn ((ref label) (ref str)) (ref str)))
            (defn label-beside (tag text) (subs text 0 (len (:text tag))))
            (defn lifted-beside-lifted ()
              (local text
                (label-beside (ref (->label :text (cut (as-str (announced \"p\")) (len (announced \"q\")))))
                              (as-str (announced \"r\"))))
              (len text))
            (type chooser (fn () (fn ((ref str)) (ref str))))
            (defn chooser () first-letter)
            (defn called-callee ()
              (local t ((chooser) (as-str (announced \"arg\"))))
              (len t))
            (type pick-ref (fn ((ref int)) (ref int)))
            (defn pick-ref (n) n)
            (defn dereferenced-call (n)
              (local t (prefix (deref (pick-ref (ref n))) (as-str (announced \"s\"))))
              (len t))
            (defn settled-literal ()
              (local t (prefix 1 (as-str (announced \"s\"))))
              (len t))
            (type applied (fn ((fn ((ref str)) (ref str)) (ref str)) (ref str)))
            (defn applied (f text) (f text))
            (defn settled-closure ()
              (local t (applied (fn (text) text) (as-str (announced \"c\"))))
              (len t))
            (defn settled-function ()
              (local t (applied first-letter (as-str (announced \"f\"))))
              (len t))
            (defn branch (flag name)
              (local t (if flag (first-letter (as-str (str name \"-n\"))) \"z\"))
              (len t))
            (defn block-tail (name)
              (local t (do (len name) (first-letter (as-str (str name \"-o\")))))
              (len t))
            (defn arm (flag name)
              (local t (match flag (true (first-letter (as-str (str name \"-p\")))) (false \"z\")))
              (len t))
            (defn page-title-letter ()
              (local t (first-letter (as-str (:title (->page :title (str \"q\"))))))
              (len t))
            (defn page-title ()
              (local t (:title (->page :title (str \"r\"))))
              (len t))
            (type tried-page (fn ((ref str)) (result int io-error)))
            (defn tried-page (name)
              (local found (try (ok (ref (->page :title (str name))))))
              (ok (len (:title found))))
            (type card-text (fn ((ref card)) (ref str)))
            (defn card-text (held) (:text held))
            (defn hoisted-card (name)
              (local text (card-text (ref (->card :page (ref (->page :title (str name))) :text \"t\"))))
              (len text))
            (defn templated-callee (name)
              (local letters (vec (as-str (str name \"-v\")) \"w\"))
              (len letters))
            (defn extended-branch (flag name)
              (local held (if flag (ref (->page :title (str name))) (ref (->page :title (str \"z\")))))
              (len (:title held)))
            (defn extended-tail (name)
              (local held (do (len name) (ref (->page :title (str name)))))
              (len (:title held)))
            (defn extended-arm (flag name)
              (local held (match flag (true (ref (->page :title (str name)))) (false (ref (->page :title (str \"z\"))))))
              (len (:title held)))
            (defn nested-in-place ()
              (local t (prefix (len (announced \"a\")) (label-text (ref (->label :text (as-str (announced \"b\")))))))
              (len t))
            (type shown-ref (fn ((ref int)) (ref int)))
            (defn shown-ref (n) n)
            (defn lent-deref (n)
              (local shown (shown-ref (ref (deref (pick-ref (ref n))))))
              (deref shown))
            (type page-after (fn (int (ref page)) (ref str)))
            (defn page-after (size page) (subs (:title page) 0 size))
            (defn written-after-code (name)
              (local t (page-after (len (announced \"w\")) (ref (->page :title (str name)))))
              (len t))
            (defstruct outer :inner label)
            (type make-outer (fn ((ref str)) outer))
            (defn make-outer (text) (->outer :inner (->label :text text)))
            (type owned-label-text (fn (label) (ref str)))
            (defn owned-label-text (tag) (:text tag))
            (defn moved-field (name)
              (local t (owned-label-text (:inner (make-outer name))))
              (len t))
            (defn scrutinee ()
              (local t (match (ref (announced \"m\")) (text (first-letter text))))
              (len t))
            (defn else-branch (flag name)
              (local t (if flag \"z\" (first-letter (as-str (str name \"-q\")))))
              (len t))
            (defn block-local (name)
              (local t (do (len name) (local letter (first-letter (as-str (str name \"-s\")))) letter))
              (len t))
            (defn nested-block-local (name)
              (local t (do (len name) (local inner (do (len name) (local letter (first-letter (as-str (str name \"-t\")))) letter)) inner))
              (len t))
            (defn unborrowed-block (name)
              (local size (do (local letter (first-letter (as-str (str name \"-u\")))) (len letter)))
              size)
            (defn block-of-places (name)
              (local t (do (len name) (local letter (first-letter name)) letter))
              (len t))
            (type label-of (fn ((ref (ref page))) (ref str)))
            (defn label-of (page) (as-str (:title page)))
            (type label-after (fn (int (ref (ref page))) (ref str)))
            (defn label-after (size page) (subs (:title page) 0 size))
            (defn ref-of-ref-local (name)
              (local page (->page :title (str name)))
              (local t (label-of (ref (ref page))))
              (len t))
            (defn ref-of-ref-temporary (name)
              (local t (label-of (ref (ref (->page :title (str name))))))
              (len t))
            (defn ref-of-ref-local-after-code (name)
              (local page (->page :title (str name)))
              (local t (label-after (len (announced \"a\")) (ref (ref page))))
              (len t))
            (defn ref-of-ref-temporary-after-code (name)
              (local t (label-after (len (announced \"a\")) (ref (ref (->page :title (str name))))))
              (len t))
            (defn field-of-ref-of-ref (name)
              (local t (first-letter (as-str (:title (ref (ref (->page :title (str name))))))))
              (len t))
            (defn field-of-ref-of-ref-local (name)
              (local page (->page :title (str name)))
              (local t (first-letter (as-str (:title (ref (ref page))))))
              (len t))
            (defn opening-block-local (name)
              (local t (first-letter (do (local text (as-str (str name \"-r\"))) (first-letter text))))
              (len t))
            (defn block-local-after-literal (name)
              (local t (first-letter (do (local suffix \"-s\") (local text (as-str (str name suffix))) (first-letter text))))
              (len t))
            (defn arm-local (flag name)
              (local t (match flag (true (local text (as-str (str name \"-w\"))) text) (false \"z\")))
              (len t))
            (defn block-local-after-call (name)
              (local t (first-letter (do (local size (len (announced \"a\"))) (local text (as-str (str name \"-t\"))) (prefix size text))))
              (len t))
            (defn block-local-after-statement (name)
              (local t (first-letter (do (announced \"a\") (local text (as-str (str name \"-u\"))) text)))
              (len t))
            (def longer
              (rust \"if {1}.len() > {0}.len() {{ {1} }} else {{ {0} }}\"
                (where ('a) (fn ((ref 'a str) (ref 'a str)) (ref 'a str)))))
            (defn template-under-owned-value ()
              (local n (len (longer (as-str (announced \"a\")) \"b\")))
              n)
            (defn borrowed-template-result ()
              (local t (longer (as-str (announced \"g\")) \"h\"))
              (len t))
            (defn template-in-closure ()
              (local f (fn () (len (longer (as-str (announced \"c\")) \"d\"))))
              (f))
            (defn template-in-block ()
              (local n (do (len (longer (as-str (announced \"e\")) \"f\"))))
              n)
            (defn template-in-arm (flag)
              (local n (match flag (_ (len (longer (as-str (announced \"i\")) \"j\")))))
              n)
            (def length-thrice
              (rust \"{{ let mut total = 0; for _ in 0..3 {{ total += {0}.len(); }} total }}\"
                (fn ((ref str)) usize)))
            (defn template-in-a-loop-argument ()
              (local n (length-thrice (longer (as-str (announced \"k\")) \"l\")))
              n)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn lifted(&self, function: &str) -> Vec<String> {
            let mut names = |base: &str| base.to_string();
            let plan = self.program.plan();
            let lifted = LentTemporaries::new(&self.rules(&plan, function), &mut names)
                .lift(self.last_let_value(function), BoundNames::AlwaysUsed);
            let mut assigned = Vec::new();
            Self::collect_owned(lifted.value(), &mut assigned);
            let mut assigned = assigned.into_iter();
            lifted
                .temporaries()
                .iter()
                .map(|temporary| match temporary.value() {
                    Some(value) => format!("short {}", self.text(value)),
                    None => {
                        let value = assigned.next().expect("each declared owner is assigned");
                        format!("in place {}", self.text(value))
                    }
                })
                .collect()
        }

        fn rules<'f>(&'f self, plan: &'f EmitPlan<'f>, function: &str) -> OwnerRules<'f> {
            OwnerRules::new(self.program.program(), plan, self.last_let_value(function))
        }

        fn collect_owned<'e>(expr: &'e TypedExpr, owned: &mut Vec<&'e TypedExpr>) {
            if let TypedExprKind::Call(callee, arguments) = &expr.kind
                && Self::assigns(callee)
            {
                Self::collect_owned(&arguments[0].value, owned);
                owned.push(&arguments[0].value);
                return;
            }
            for child in expr.children() {
                Self::collect_owned(child, owned);
            }
        }

        fn rewritten(&self, function: &str) -> String {
            let mut names = |base: &str| base.to_string();
            let plan = self.program.plan();
            let lifted = LentTemporaries::new(&self.rules(&plan, function), &mut names)
                .lift(self.last_let_value(function), BoundNames::AlwaysUsed);
            Self::named_leaves(lifted.value()).join(" ")
        }

        fn named_leaves(expr: &TypedExpr) -> Vec<String> {
            match &expr.kind {
                TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                    vec![template.template.to_string()]
                }
                TypedExprKind::Call(callee, arguments) if Self::assigns(callee) => {
                    vec![format!("assign {}", Self::source(&arguments[0].value))]
                }
                TypedExprKind::Borrow(_, inner)
                    if Self::named_leaves(inner)
                        .iter()
                        .any(|leaf| leaf.starts_with("assign")) =>
                {
                    vec![format!("borrowed {}", Self::named_leaves(inner).join(" "))]
                }
                _ => expr
                    .children()
                    .into_iter()
                    .flat_map(Self::named_leaves)
                    .collect(),
            }
        }

        fn assigns(callee: &TypedExpr) -> bool {
            AssignedInPlace::is_assignment(callee)
        }

        fn source(expr: &TypedExpr) -> &'static str {
            &Self::SOURCE[expr.span.range()]
        }

        fn last_let_value(&self, function: &str) -> &TypedExpr {
            self.program.last_let_value(function)
        }

        fn text(&self, expr: &TypedExpr) -> &'static str {
            self.program.text(expr)
        }
    }

    #[test]
    fn lifts_a_string_lent_through_as_str() {
        assert_eq!(
            LiftFixture::new().lifted("as-str-argument"),
            ["short (str name \"-a\")",]
        );
    }

    #[test]
    fn names_a_short_form_owner_where_the_value_was() {
        assert_eq!(LiftFixture::new().rewritten("as-str-argument"), "owner");
    }

    #[test]
    fn keeps_a_temporary_whose_borrow_ends_in_the_statement() {
        assert!(LiftFixture::new().lifted("owned-result").is_empty());
    }

    #[test]
    fn keeps_a_borrowed_local() {
        assert!(LiftFixture::new().lifted("borrowed-place").is_empty());
    }

    #[test]
    fn keeps_a_written_borrow_that_rust_extends_to_the_binding() {
        assert!(LiftFixture::new().lifted("written-borrow").is_empty());
    }

    #[test]
    fn lifts_a_written_borrow_passed_to_a_call() {
        assert_eq!(
            LiftFixture::new().lifted("written-borrow-argument"),
            ["short (->page :title (str name \"-e\"))",]
        );
    }

    #[test]
    fn lifts_a_struct_the_call_borrows() {
        assert_eq!(
            LiftFixture::new().lifted("borrowed-argument"),
            ["short (->page :title (str name \"-f\"))",]
        );
    }

    #[test]
    fn lifts_a_temporary_lent_to_a_struct_field() {
        assert_eq!(
            LiftFixture::new().lifted("struct-field"),
            ["short (str name \"-g\")",]
        );
    }

    #[test]
    fn lifts_a_temporary_lent_to_a_variant_payload() {
        assert_eq!(
            LiftFixture::new().lifted("variant-payload"),
            ["short (str name \"-h\")",]
        );
    }

    #[test]
    fn keeps_a_written_borrow_in_a_struct_field_that_rust_extends() {
        assert!(
            LiftFixture::new()
                .lifted("struct-written-borrow")
                .is_empty()
        );
    }

    #[test]
    fn keeps_a_written_borrow_in_a_variant_payload_that_rust_extends() {
        assert!(
            LiftFixture::new()
                .lifted("variant-written-borrow")
                .is_empty()
        );
    }

    #[test]
    fn lifts_a_temporary_lent_through_a_tried_call() {
        assert_eq!(
            LiftFixture::new().lifted("tried"),
            ["short (str name \"-i\")",]
        );
    }

    #[test]
    fn keeps_a_borrowed_field_of_a_parameter() {
        assert!(LiftFixture::new().lifted("field-letter").is_empty());
    }

    #[test]
    fn lifts_a_written_borrow_without_an_earlier_binding_for_it() {
        assert_eq!(
            LiftFixture::new().lifted("two-written-borrows"),
            [
                "short (->page :title (str name))",
                "in place (announced \"y\")",
            ]
        );
    }

    #[test]
    fn keeps_a_borrowed_field_of_an_owned_local() {
        assert!(LiftFixture::new().lifted("owned-field").is_empty());
    }

    #[test]
    fn lifts_a_temporary_that_a_lifted_value_lends_first() {
        assert_eq!(
            LiftFixture::new().lifted("lent-inside-lifted"),
            [
                "short (str name \"-l\")",
                "short (->label :text (as-str (str name \"-l\")))",
            ]
        );
    }

    #[test]
    fn lifts_a_temporary_lent_inside_a_written_borrow_rust_extends() {
        assert_eq!(
            LiftFixture::new().lifted("written-borrow-of-struct"),
            ["short (str name \"-m\")",]
        );
    }

    #[test]
    fn keeps_a_written_borrow_of_a_field_of_a_local() {
        assert!(LiftFixture::new().lifted("lent-field").is_empty());
    }

    #[test]
    fn lifts_a_value_after_a_lifted_value_that_holds_a_call() {
        assert_eq!(
            LiftFixture::new().lifted("lifted-beside-lifted"),
            [
                "short (announced \"p\")",
                "short (->label :text (cut (as-str (announced \"p\")) (len (announced \"q\"))))",
                "in place (announced \"r\")",
            ]
        );
    }

    #[test]
    fn assigns_every_later_owner_in_place() {
        assert_eq!(
            LiftFixture::new().rewritten("nested-earlier"),
            "assign (announced \"c\") assign (announced \"e\")"
        );
    }

    #[test]
    fn assigns_in_place_in_a_branch() {
        assert_eq!(
            LiftFixture::new().rewritten("branch"),
            "assign (str name \"-n\")"
        );
    }

    #[test]
    fn assigns_in_place_in_a_block_tail() {
        assert_eq!(
            LiftFixture::new().rewritten("block-tail"),
            "assign (str name \"-o\")"
        );
    }

    #[test]
    fn assigns_in_place_in_a_match_arm() {
        assert_eq!(
            LiftFixture::new().rewritten("arm"),
            "assign (str name \"-p\")"
        );
    }

    #[test]
    fn lifts_a_temporary_whose_field_is_borrowed() {
        assert_eq!(
            LiftFixture::new().lifted("page-title-letter"),
            ["short (->page :title (str \"q\"))",]
        );
    }

    #[test]
    fn keeps_a_borrowed_field_of_a_temporary_that_rust_extends() {
        assert!(LiftFixture::new().lifted("page-title").is_empty());
    }

    #[test]
    fn lifts_a_written_borrow_in_a_tried_value() {
        assert_eq!(
            LiftFixture::new().lifted("tried-page"),
            ["short (->page :title (str name))",]
        );
    }

    #[test]
    fn keeps_a_borrow_that_a_short_form_owner_extends() {
        assert_eq!(
            LiftFixture::new().lifted("hoisted-card"),
            ["short (->card :page (ref (->page :title (str name))) :text \"t\")",]
        );
    }

    #[test]
    fn keeps_a_written_borrow_that_rust_extends_through_a_branch() {
        assert!(LiftFixture::new().lifted("extended-branch").is_empty());
    }

    #[test]
    fn keeps_a_written_borrow_that_rust_extends_through_a_block_tail() {
        assert!(LiftFixture::new().lifted("extended-tail").is_empty());
    }

    #[test]
    fn keeps_a_written_borrow_that_rust_extends_through_a_match_arm() {
        assert!(LiftFixture::new().lifted("extended-arm").is_empty());
    }

    #[test]
    fn assigns_a_temporary_inside_an_assigned_owner_first() {
        assert_eq!(
            LiftFixture::new().lifted("nested-in-place"),
            [
                "in place (announced \"b\")",
                "in place (->label :text (as-str (announced \"b\")))",
            ]
        );
    }

    #[test]
    fn keeps_a_lent_dereference() {
        assert!(LiftFixture::new().lifted("lent-deref").is_empty());
    }

    #[test]
    fn assigns_a_written_borrow_in_place_of_the_borrow() {
        assert_eq!(
            LiftFixture::new().rewritten("written-after-code"),
            "assign (->page :title (str name))"
        );
    }

    #[test]
    fn keeps_a_field_moved_out_of_a_temporary() {
        assert!(LiftFixture::new().lifted("moved-field").is_empty());
    }

    #[test]
    fn lifts_a_written_borrow_that_a_match_checks() {
        assert_eq!(
            LiftFixture::new().lifted("scrutinee"),
            ["in place (announced \"m\")",]
        );
    }

    #[test]
    fn lifts_a_temporary_lent_only_in_an_else_branch() {
        assert_eq!(
            LiftFixture::new().lifted("else-branch"),
            ["in place (str name \"-q\")",]
        );
    }

    #[test]
    fn assigns_the_owner_of_a_block_local_ahead_of_its_let() {
        assert_eq!(
            LiftFixture::new().rewritten("block-local"),
            "{0} = {1} owner format!(\"{format 0}-s\", {&0}) owner"
        );
    }

    #[test]
    fn assigns_the_owner_of_a_nested_block_local_ahead_of_its_let() {
        assert_eq!(
            LiftFixture::new().rewritten("nested-block-local"),
            "{0} = {1} owner format!(\"{format 0}-t\", {&0}) owner"
        );
    }

    #[test]
    fn leaves_the_owners_inside_a_block_whose_value_holds_no_borrow() {
        assert!(LiftFixture::new().lifted("unborrowed-block").is_empty());
    }

    #[test]
    fn leaves_a_block_whose_locals_borrow_no_temporary() {
        assert!(LiftFixture::new().lifted("block-of-places").is_empty());
    }

    #[test]
    fn binds_the_borrow_of_a_local_that_is_borrowed_again() {
        assert_eq!(
            LiftFixture::new().lifted("ref-of-ref-local"),
            ["short (ref page)"]
        );
    }

    #[test]
    fn binds_the_borrow_of_a_temporary_that_is_borrowed_again() {
        assert_eq!(
            LiftFixture::new().lifted("ref-of-ref-temporary"),
            ["short (ref (->page :title (str name)))"]
        );
    }

    #[test]
    fn assigns_the_borrow_of_a_local_that_is_borrowed_again_in_place() {
        assert_eq!(
            LiftFixture::new().rewritten("ref-of-ref-local-after-code"),
            "assign (ref page)"
        );
    }

    #[test]
    fn assigns_each_borrow_of_a_borrowed_temporary_in_place() {
        assert_eq!(
            LiftFixture::new().lifted("ref-of-ref-temporary-after-code"),
            [
                "in place (->page :title (str name))",
                "in place (->page :title (str name))",
            ]
        );
    }

    #[test]
    fn binds_the_temporary_whose_field_is_read_through_two_borrows() {
        assert_eq!(
            LiftFixture::new().lifted("field-of-ref-of-ref"),
            ["short (->page :title (str name))"]
        );
    }

    #[test]
    fn keeps_a_local_whose_field_is_read_through_two_borrows() {
        assert!(
            LiftFixture::new()
                .lifted("field-of-ref-of-ref-local")
                .is_empty()
        );
    }

    #[test]
    fn binds_a_temporary_that_a_block_local_lends_before_the_block() {
        assert_eq!(
            LiftFixture::new().lifted("opening-block-local"),
            ["short (str name \"-r\")"]
        );
    }

    #[test]
    fn assigns_a_temporary_that_reads_an_earlier_block_local_in_place() {
        assert_eq!(
            LiftFixture::new().lifted("block-local-after-literal"),
            ["in place (str name suffix)"]
        );
    }

    #[test]
    fn assigns_a_temporary_that_a_match_arm_local_lends_in_place() {
        assert_eq!(
            LiftFixture::new().lifted("arm-local"),
            ["in place (str name \"-w\")"]
        );
    }

    #[test]
    fn assigns_a_temporary_that_a_block_local_lends_after_a_call_in_place() {
        assert_eq!(
            LiftFixture::new().lifted("block-local-after-call"),
            ["in place (str name \"-t\")"]
        );
    }

    #[test]
    fn assigns_a_temporary_that_a_block_local_lends_after_a_statement_in_place() {
        assert_eq!(
            LiftFixture::new().lifted("block-local-after-statement"),
            ["in place (str name \"-u\")"]
        );
    }

    #[test]
    fn lifts_a_temporary_that_a_binding_template_under_an_owned_value_borrows() {
        assert_eq!(
            LiftFixture::new().lifted("template-under-owned-value"),
            ["in place (announced \"a\")",]
        );
    }

    #[test]
    fn lifts_a_temporary_of_a_borrowed_template_result_once() {
        assert_eq!(
            LiftFixture::new().lifted("borrowed-template-result"),
            ["in place (announced \"g\")",]
        );
    }

    #[test]
    fn leaves_a_binding_template_in_a_closure_to_the_closure() {
        assert!(LiftFixture::new().lifted("template-in-closure").is_empty());
    }

    #[test]
    fn leaves_a_binding_template_in_a_block_to_the_block() {
        assert!(LiftFixture::new().lifted("template-in-block").is_empty());
    }

    #[test]
    fn leaves_a_binding_template_in_a_match_arm_to_the_arm() {
        assert!(LiftFixture::new().lifted("template-in-arm").is_empty());
    }

    #[test]
    fn leaves_a_binding_template_that_another_template_runs_in_a_loop() {
        assert!(
            LiftFixture::new()
                .lifted("template-in-a-loop-argument")
                .is_empty()
        );
    }
}
