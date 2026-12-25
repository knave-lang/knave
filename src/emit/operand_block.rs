use super::lifted_temporary::LiftedTemporary;
use super::lifted_value::LiftedValue;
use super::tree_position::TreePosition;
use crate::types::{TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind};

pub struct OperandBlock {
    site: TreePosition,
}

impl OperandBlock {
    pub fn along(path: &[&TypedExpr]) -> Option<Self> {
        let (_, around) = path.split_last()?;
        around
            .iter()
            .any(|node| !matches!(node.kind, TypedExprKind::Control(_)))
            .then(|| Self {
                site: TreePosition::along(path),
            })
    }

    pub fn keep_owners(
        &self,
        root: &mut TypedExpr,
        lift: impl for<'b> FnOnce(&'b TypedExpr) -> LiftedValue<'b, TypedExpr>,
    ) -> Vec<LiftedTemporary> {
        let block = self.site.node_mut(root);
        let lifted = lift(block);
        if lifted.lifts_nothing() {
            return Vec::new();
        }
        let (temporaries, kept) = lifted.into_parts();
        let (declarations, assignments): (Vec<_>, Vec<_>) = temporaries
            .into_iter()
            .map(LiftedTemporary::declared_apart)
            .unzip();
        *block = Self::assigning(assignments.into_iter().flatten(), kept);
        declarations
    }

    fn assigning(owners: impl Iterator<Item = TypedExpr>, mut block: TypedExpr) -> TypedExpr {
        if let TypedExprKind::Control(TypedControl::Block(TypedBlock { items })) = &mut block.kind {
            items.splice(..0, owners.map(TypedBodyItem::Expr));
        }
        block
    }
}

#[cfg(test)]
mod tests {
    use crate::emit::expression_statement::ExpressionStatement;
    use crate::emit::lent_temporaries::LentTemporaries;
    use crate::emit::test_program::TestProgram;

    struct OperandFixture {
        program: TestProgram,
    }

    impl OperandFixture {
        const SOURCE: &str = "
            (type announced (fn ((ref str)) string))
            (defn announced (text) (str text))
            (defn doubled (size) (* size 2))
            (defn written-type ()
              (local n (len (the (vec (ref str)) (vec (as-str (announced \"a\"))))))
              n)
            (defn tail ()
              (local n (len (do (println 1) (vec (as-str (announced \"b\"))))))
              n)
            (defn block-local ()
              (local n (len (let (text (announced \"c\")) (println 1) (as-str text))))
              n)
            (defn in-a-branch (flag)
              (local n (len (if flag (do (println 1) (vec (as-str (announced \"d\")))) (vec \"e\"))))
              n)
            (defn owned-value ()
              (local n (doubled (let (text (vec (as-str (announced \"f\")))) (println 1) (len text))))
              n)
            (defn branch (flag)
              (local t (if flag (do (println 1) (vec (as-str (announced \"g\")))) (vec \"h\")))
              (len t))
            (def longer
              (rust \"if {1}.len() > {0}.len() {{ {1} }} else {{ {0} }}\"
                (where ('a) (fn ((ref 'a str) (ref 'a str)) (ref 'a str)))))
            (defn owned-tail ()
              (local n (doubled (do (println 1) (len (longer (as-str (announced \"i\")) \"j\")))))
              n)
            (defn matched (flag)
              (local n (len (match flag (true (vec (as-str (announced \"k\")))) (false (vec \"l\")))))
              n)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn kept_before_the_statement(&self, function: &str) -> usize {
            let mut names = |base: &str| base.to_string();
            let plan = self.program.plan();
            let value = self.program.last_let_value(function);
            LentTemporaries::new(self.program.program(), &plan, &mut names)
                .lift(&ExpressionStatement::leading(value))
                .temporaries()
                .len()
        }
    }

    #[test]
    fn an_operand_block_keeps_its_owners_before_the_statement() {
        let fixture = OperandFixture::new();
        for function in ["written-type", "tail", "block-local", "in-a-branch"] {
            assert_eq!(fixture.kept_before_the_statement(function), 1, "{function}");
        }
    }

    #[test]
    fn a_block_that_is_no_operand_or_holds_no_borrow_keeps_none() {
        let fixture = OperandFixture::new();
        for function in ["owned-value", "owned-tail", "matched", "branch"] {
            assert_eq!(fixture.kept_before_the_statement(function), 0, "{function}");
        }
    }
}
