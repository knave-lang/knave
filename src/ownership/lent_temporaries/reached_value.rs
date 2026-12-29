use super::read::Step;
use crate::core::BindingId;
use crate::types::TypedExpr;

pub struct ReachedValue<'e> {
    value: &'e TypedExpr,
    owner: Option<BindingId>,
    locals_outward: Vec<BindingId>,
    views: Vec<&'e TypedExpr>,
}

impl<'e> ReachedValue<'e> {
    pub fn of(value: &'e TypedExpr) -> Self {
        Self {
            value,
            owner: value.place_root(),
            locals_outward: Vec::new(),
            views: Vec::new(),
        }
    }

    pub fn bound_to(mut self, local: &TypedExpr, bound: &TypedExpr) -> Self {
        let moves_into_local = std::ptr::eq(self.value, bound);
        if moves_into_local {
            self.owner = local.place_root();
        } else {
            self.locals_outward.extend(local.place_root());
        }
        self
    }

    pub(super) fn past(self, step: Step<'e>) -> Self {
        match step {
            Step::Binding(local, bound) => self.bound_to(local, bound),
            Step::View(view) => self.viewed_by(view),
            Step::Same => self,
        }
    }

    fn viewed_by(mut self, view: &'e TypedExpr) -> Self {
        self.views.push(view);
        self
    }

    pub fn value(&self) -> &'e TypedExpr {
        self.value
    }

    pub fn innermost_local(&self) -> Option<BindingId> {
        self.locals().next()
    }

    pub fn locals(&self) -> impl Iterator<Item = BindingId> {
        (self.owner.into_iter()).chain(self.locals_outward.iter().copied())
    }

    pub fn views(&self) -> &[&'e TypedExpr] {
        &self.views
    }
}

#[cfg(test)]
mod tests {
    use super::ReachedValue;
    use crate::core::{BindingId, Literal};
    use crate::source::{SourceId, Span};
    use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

    struct ValueFixture;

    impl ValueFixture {
        const OWNER: BindingId = BindingId::from_index(1);
        const VIEW: BindingId = BindingId::from_index(2);
        const EARLIER_OWNER: BindingId = BindingId::from_index(3);

        fn temporary() -> TypedExpr {
            Self::leaf(TypedLeaf::Literal(Literal::Bool(true)))
        }

        fn local(binding: BindingId) -> TypedExpr {
            Self::leaf(TypedLeaf::Local(binding))
        }

        fn leaf(leaf: TypedLeaf) -> TypedExpr {
            TypedExpr {
                kind: TypedExprKind::Leaf(leaf),
                ty: Type::bool(),
                span: Span::new(SourceId::new(0), 0..1),
            }
        }

        fn locals(reached: &ReachedValue) -> Vec<BindingId> {
            reached.locals().collect()
        }
    }

    #[test]
    fn a_value_moved_into_a_local_changes_its_owner() {
        let value = ValueFixture::local(ValueFixture::EARLIER_OWNER);
        let reached =
            ReachedValue::of(&value).bound_to(&ValueFixture::local(ValueFixture::OWNER), &value);
        assert_eq!(reached.innermost_local(), Some(ValueFixture::OWNER));
        assert_eq!(ValueFixture::locals(&reached), [ValueFixture::OWNER]);
    }

    #[test]
    fn a_local_that_borrows_a_value_leaves_its_owner() {
        let value = ValueFixture::local(ValueFixture::OWNER);
        let borrow = ValueFixture::temporary();
        let reached =
            ReachedValue::of(&value).bound_to(&ValueFixture::local(ValueFixture::VIEW), &borrow);
        assert_eq!(reached.innermost_local(), Some(ValueFixture::OWNER));
        assert_eq!(
            ValueFixture::locals(&reached),
            [ValueFixture::OWNER, ValueFixture::VIEW]
        );
    }

    #[test]
    fn a_temporary_is_reached_first_through_the_local_that_borrows_it() {
        let value = ValueFixture::temporary();
        let borrow = ValueFixture::temporary();
        let reached =
            ReachedValue::of(&value).bound_to(&ValueFixture::local(ValueFixture::VIEW), &borrow);
        assert_eq!(reached.innermost_local(), Some(ValueFixture::VIEW));
    }
}
