use crate::types::instantiation::TypeShape;
use crate::types::ty::{Type, Unborrowed};
use crate::types::typed::{TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind};

#[derive(Default)]
pub(in crate::types::instantiation) struct EmittedBranches {
    results: Vec<Type>,
}

impl EmittedBranches {
    pub(in crate::types::instantiation) fn add(&mut self, branch: &TypedExpr, result: Type) {
        if !Self::repeats_at_the_end(branch) {
            self.results.push(result);
        }
    }

    pub(in crate::types::instantiation) fn add_block(&mut self, branch: &TypedBlock, result: Type) {
        if !Self::block_repeats_at_the_end(branch) {
            self.results.push(result);
        }
    }

    pub(in crate::types::instantiation) fn agreed_type(&self) -> Type {
        let size_behind = |result: &&Type| TypeShape::of(Unborrowed::of(result)).size();
        let Some(fullest) = self.results.iter().max_by_key(size_behind) else {
            return Type::unit();
        };
        let fewest = self.results.iter().map(Self::borrow_depth).min();
        let excess = Self::borrow_depth(fullest) - fewest.unwrap_or_default();
        TypeShape::of(fullest).referent_at(excess).clone()
    }

    fn borrow_depth(result: &Type) -> usize {
        match result {
            Type::Ref(_, inner) | Type::Mut(_, inner) => 1 + Self::borrow_depth(inner),
            _ => 0,
        }
    }

    fn repeats_at_the_end(branch: &TypedExpr) -> bool {
        match &branch.kind {
            TypedExprKind::Recur(_) => true,
            TypedExprKind::Control(TypedControl::Block(block)) => {
                Self::block_repeats_at_the_end(block)
            }
            _ => false,
        }
    }

    fn block_repeats_at_the_end(block: &TypedBlock) -> bool {
        matches!(block.items.last(), Some(TypedBodyItem::Expr(last)) if Self::repeats_at_the_end(last))
    }
}

#[cfg(test)]
mod tests {
    use super::EmittedBranches;
    use crate::core::BindingId;
    use crate::source::{SourceId, Span};
    use crate::types::ty::Type;
    use crate::types::typed::{
        TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
    };

    struct BranchFixture;

    impl BranchFixture {
        fn agreed(results: [Type; 2]) -> Type {
            EmittedBranches {
                results: results.into(),
            }
            .agreed_type()
        }

        fn list_of(item: Type) -> Type {
            Type::Named(BindingId::from_index(0), vec![item])
        }

        fn keeps(kind: TypedExprKind) -> bool {
            let mut branches = EmittedBranches::default();
            branches.add(&Self::expr(kind), Type::unit());
            !branches.results.is_empty()
        }

        fn block(last: TypedExprKind) -> TypedExprKind {
            let items = vec![TypedBodyItem::Expr(Self::expr(last))];
            TypedExprKind::Control(TypedControl::Block(TypedBlock { items }))
        }

        fn local() -> TypedExprKind {
            TypedExprKind::Leaf(TypedLeaf::Local(BindingId::from_index(0)))
        }

        fn expr(kind: TypedExprKind) -> TypedExpr {
            TypedExpr {
                kind,
                ty: Type::unit(),
                span: Span::new(SourceId::new(0), 0..0),
            }
        }
    }

    #[test]
    fn branches_agree_on_the_fewest_outer_references() {
        let lent = Type::shared(Type::unit());
        for results in [[lent.clone(), Type::unit()], [Type::unit(), lent.clone()]] {
            assert_eq!(BranchFixture::agreed(results), Type::unit());
        }
        assert_eq!(BranchFixture::agreed([lent.clone(), lent.clone()]), lent);
    }

    #[test]
    fn a_branch_that_does_not_show_a_part_takes_it_from_the_other() {
        let shown = BranchFixture::list_of(Type::shared(Type::unit()));
        let dropped = BranchFixture::list_of(Type::unit());
        for results in [
            [shown.clone(), dropped.clone()],
            [Type::shared(dropped), shown.clone()],
        ] {
            assert_eq!(BranchFixture::agreed(results), shown);
        }
    }

    #[test]
    fn a_branch_that_ends_in_a_repeat_has_no_result() {
        let repeat = || TypedExprKind::Recur(Vec::new());
        assert!(!BranchFixture::keeps(repeat()));
        assert!(!BranchFixture::keeps(BranchFixture::block(repeat())));
        assert!(BranchFixture::keeps(BranchFixture::local()));
        assert!(BranchFixture::keeps(BranchFixture::block(
            BranchFixture::local()
        )));
    }

    #[test]
    fn no_branch_with_a_result_leaves_the_unit_type() {
        assert_eq!(EmittedBranches::default().agreed_type(), Type::unit());
    }
}
