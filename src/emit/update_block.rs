use super::update_argument::UpdateArgument;
use crate::ownership::StructUpdateOrder;
use crate::types::{
    PassedCall, SyntheticTemplate, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub struct UpdateBlock;

impl UpdateBlock {
    pub fn is_written_for(form: &TypedExpr) -> bool {
        match &form.kind {
            TypedExprKind::Assoc(..) => true,
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, _)) => Self::binds_base(base),
            _ => PassedCall::of(form).is_some_and(|call| Self::is_map_update(call.callee)),
        }
    }

    fn binds_base(base: &TypedExpr) -> bool {
        matches!(StructUpdateOrder::of(base), StructUpdateOrder::BaseFirst)
            && !UpdateArgument::repeats(base)
    }

    fn is_map_update(callee: &TypedExpr) -> bool {
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(template))
            if template.template.as_ref() == SyntheticTemplate::MAP_UPDATE.text())
    }
}

#[cfg(test)]
mod tests {
    use super::UpdateBlock;
    use crate::emit::test_program::TestProgram;

    struct UpdateFixture;

    impl UpdateFixture {
        const SOURCE: &'static str = "
            (defstruct point :x int :y int)
            (defn origin () (->point :x 0 :y 0))
            (defn of-a-local () (local p (origin)) (local x (assoc p :x 1)) (:x x))
            (defn of-a-call () (local x (assoc (origin) :x 1)) (:x x))
            (defn of-a-vector () (local x (assoc (vec 1) 0 2)) (len x))
            (defn of-a-map ()
              (local x (update (hash-map \"a\" 1) \"a\" (fn (n) (+ n 1)) 0)) (len x))
            (defn of-no-update () (local x (origin)) (:x x))
            (defn main ())";

        fn is_written_for(function: &str) -> bool {
            let program = TestProgram::with_inferred_modes(Self::SOURCE);
            UpdateBlock::is_written_for(program.last_let_value(function))
        }
    }

    #[test]
    fn an_update_that_binds_its_base_is_a_block() {
        assert!(UpdateFixture::is_written_for("of-a-call"));
        assert!(UpdateFixture::is_written_for("of-a-vector"));
        assert!(UpdateFixture::is_written_for("of-a-map"));
    }

    #[test]
    fn an_update_of_a_local_is_no_block() {
        assert!(!UpdateFixture::is_written_for("of-a-local"));
    }

    #[test]
    fn another_call_is_no_block() {
        assert!(!UpdateFixture::is_written_for("of-no-update"));
    }
}
