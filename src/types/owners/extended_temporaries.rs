use rustc_hash::FxHashSet;

use super::lending_expression::LendingExpression;
use super::loan::Loan;
use super::temporary_scope::TemporaryScope;
use crate::core::ArgumentArrangement;
use crate::types::{
    BorrowedIndex, TypedArgument, TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedProgram,
    TypedStructExpr,
};

pub struct ExtendedTemporaries<'p> {
    program: &'p TypedProgram,
    places: FxHashSet<*const TypedExpr>,
}

impl<'p> ExtendedTemporaries<'p> {
    pub fn by_rust(bound: &TypedExpr, program: &'p TypedProgram) -> Self {
        let mut extended = Self {
            program,
            places: FxHashSet::default(),
        };
        extended.operand(bound);
        extended
    }

    pub fn by_the_emitter(bound: &TypedExpr, program: &'p TypedProgram) -> Self {
        let mut extended = Self::by_rust(bound, program);
        extended.lent_by(bound);
        extended
    }

    fn lent_by(&mut self, expr: &TypedExpr) {
        if !self.program.type_holds_borrow(&expr.ty) {
            return;
        }
        LendingExpression::new(expr).for_each_loan(TemporaryScope::Binding, |loan| self.lent(loan));
    }

    fn lent(&mut self, loan: Loan<'_>) {
        match loan {
            Loan::Temporary(temporary) => self.lifted(temporary),
            Loan::Operand(operand, _) | Loan::Place(operand, _) => {
                match LendingExpression::new(operand).borrowed_temporary() {
                    Some(temporary) => self.lifted(temporary),
                    None => self.lent_by(operand),
                }
            }
            Loan::Through(borrow) => self.lent(LendingExpression::new(borrow).loan_through()),
        }
    }

    fn lifted(&mut self, temporary: &TypedExpr) {
        self.places.insert(std::ptr::from_ref(temporary));
        self.operand(temporary);
        self.lent_by(temporary);
    }

    pub fn include(&self, temporary: &TypedExpr) -> bool {
        self.places.contains(&std::ptr::from_ref(temporary))
    }

    fn operand(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Borrow(_, value) => self.place(value),
            TypedExprKind::Deref(borrow) => {
                if let TypedExprKind::Borrow(_, value) = &borrow.kind {
                    self.operand(value);
                }
            }
            TypedExprKind::Variant(_, values, _) => {
                values.iter().for_each(|value| self.operand(value));
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                fields.iter().for_each(|(_, value)| self.operand(value));
            }
            TypedExprKind::Control(control) => self.chosen(control),
            TypedExprKind::Call(callee, arguments) => self.arguments(callee, arguments),
            _ => {}
        }
    }

    fn chosen(&mut self, control: &TypedControl) {
        match control {
            TypedControl::Block(block) => self.tail(block),
            TypedControl::If(_, then, otherwise) => {
                self.operand(then);
                self.operand(otherwise);
            }
            TypedControl::Match(matched) => {
                matched.arms.iter().for_each(|arm| self.tail(&arm.body));
            }
        }
    }

    fn place(&mut self, value: &TypedExpr) {
        self.places.insert(std::ptr::from_ref(value));
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.projected(owner),
            _ => self.operand(value),
        }
    }

    fn projected(&mut self, owner: &TypedExpr) {
        self.places.insert(std::ptr::from_ref(owner));
        if let TypedExprKind::Struct(TypedStructExpr::Field(inner, _))
        | TypedExprKind::Borrow(_, inner) = &owner.kind
        {
            self.projected(inner);
        }
    }

    fn tail(&mut self, block: &TypedBlock) {
        if let Some(tail) = block.tail() {
            self.operand(tail);
        }
    }

    fn arguments(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        let templates = &self.program.templates.borrows;
        let borrows_an_index = templates.read_template(callee, false, |template, _| {
            BorrowedIndex::place(template.text()).is_some()
        });
        let arranges_a_tuple = templates.read_template(callee, false, |template, _| {
            ArgumentArrangement::of(template).is_the_whole_template()
        });
        if borrows_an_index && let Some(owner) = arguments.first() {
            self.projected(&owner.value);
        } else if arranges_a_tuple {
            arguments.iter().for_each(|part| self.operand(&part.value));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ExtendedTemporaries;
    use crate::core::PrimitiveType;
    use crate::types::{Type, TypedExpr, TypedExprKind, TypedProgramFixture};

    struct ExtendedFixture {
        program: TypedProgramFixture,
    }

    impl ExtendedFixture {
        const DECLARATIONS: &str = "
            (defstruct (held 'a) :text (ref 'a string))
            (defstruct note :body string)
            (defstruct folder :note note)
            (defstruct (titled 'a) :letter (ref 'a str))
            (type first-letter (fn ((ref str)) (ref str)))
            (defn first-letter (text) (subs text 0 1))
            (type announced (fn ((ref str)) string))
            (defn announced (text) (str text))";

        fn binding(value: &str) -> Self {
            let source = format!(
                "{}
                (defn bound (count) (local kept {value}) (println (str count)) kept)
                (defn main ())",
                Self::DECLARATIONS
            );
            Self {
                program: TypedProgramFixture::new(&source),
            }
        }

        fn is_extended_by_rust(&self) -> bool {
            self.include_each_call(&ExtendedTemporaries::by_rust(
                self.bound(),
                self.program.program(),
            ))
        }

        fn is_extended_by_the_emitter(&self) -> bool {
            self.include_each_call(&ExtendedTemporaries::by_the_emitter(
                self.bound(),
                self.program.program(),
            ))
        }

        fn include_each_call(&self, extended: &ExtendedTemporaries) -> bool {
            let mut calls = Vec::new();
            Self::collect_calls_of_a_string(self.bound(), &mut calls);
            assert!(!calls.is_empty());
            calls.into_iter().all(|call| extended.include(call))
        }

        fn bound(&self) -> &TypedExpr {
            self.program.last_let_value("bound")
        }

        fn collect_calls_of_a_string<'e>(expr: &'e TypedExpr, calls: &mut Vec<&'e TypedExpr>) {
            if expr.ty == Type::Primitive(PrimitiveType::String)
                && matches!(expr.kind, TypedExprKind::Call(..))
            {
                calls.push(expr);
            }
            for child in expr.children() {
                Self::collect_calls_of_a_string(child, calls);
            }
        }
    }

    #[test]
    fn rust_extends_a_borrowed_operand_of_each_built_value() {
        for value in [
            "(ref (announced \"a\"))",
            "(ref (ref (announced \"a\")))",
            "(some (ref (announced \"a\")))",
            "(->held :text (ref (announced \"a\")))",
            "(pair (ref (announced \"a\")) 1)",
        ] {
            assert!(
                ExtendedFixture::binding(value).is_extended_by_rust(),
                "{value}"
            );
        }
    }

    #[test]
    fn rust_extends_each_owner_of_a_borrowed_field() {
        let value = "(ref (:body (:note (->folder :note (->note :body (announced \"a\"))))))";
        let fixture = ExtendedFixture::binding(value);
        let TypedExprKind::Borrow(_, body) = &fixture.bound().kind else {
            panic!("the value is a borrow");
        };
        let extended = ExtendedTemporaries::by_rust(fixture.bound(), fixture.program.program());
        let note = body.children()[0];
        let folder = note.children()[0];
        assert!(extended.include(note));
        assert!(extended.include(folder));
    }

    #[test]
    fn rust_extends_a_borrowed_operand_of_each_branch_and_block_tail() {
        for value in [
            "(let (n 1) (ref (announced \"a\")))",
            "(if (= count 1) (ref (announced \"a\")) (ref (announced \"a\")))",
            "(match count (1 (ref (announced \"a\"))) (_ (ref (announced \"b\"))))",
        ] {
            assert!(
                ExtendedFixture::binding(value).is_extended_by_rust(),
                "{value}"
            );
        }
    }

    #[test]
    fn rust_extends_nothing_behind_a_dereference_or_inside_a_projected_struct() {
        for value in [
            "(ref (deref (if (= count 1) (ref (ref (announced \"a\"))) (ref (ref (announced \"b\"))))))",
            "(ref (:text (->held :text (ref (announced \"a\")))))",
        ] {
            assert!(
                !ExtendedFixture::binding(value).is_extended_by_rust(),
                "{value}"
            );
        }
    }

    #[test]
    fn the_emitter_extends_an_operand_behind_a_folded_reference() {
        let value =
            "(:letter (ref (ref (->titled :letter (first-letter (as-str (announced \"a\")))))))";
        assert!(ExtendedFixture::binding(value).is_extended_by_the_emitter());
    }

    #[test]
    fn only_the_emitter_extends_the_argument_of_a_call() {
        let fixture = ExtendedFixture::binding("(first-letter (as-str (announced \"a\")))");
        assert!(!fixture.is_extended_by_rust());
        assert!(fixture.is_extended_by_the_emitter());
    }
}
