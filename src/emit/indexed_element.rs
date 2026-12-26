use crate::types::{Type, TypedExpr};

pub(super) struct IndexedElement<'t> {
    ty: &'t Type,
}

impl<'t> IndexedElement<'t> {
    pub(super) fn read_by(index: &'t TypedExpr) -> Self {
        Self::of(match &index.ty {
            Type::Ref(_, element) => element,
            element => element,
        })
    }

    fn of(ty: &'t Type) -> Self {
        Self { ty }
    }

    pub(super) fn beneath_references(&self) -> &'t Type {
        match self.ty {
            Type::Ref(_, referent) | Type::Mut(_, referent) => {
                Self::of(referent).beneath_references()
            }
            innermost => innermost,
        }
    }

    pub(super) fn borrow_beneath_references(&self) -> String {
        let layers = self.ty.depth_of_references_and_muts();
        if self.ends_in_a_shared_reference() {
            "*".repeat(layers - 1)
        } else {
            Self::borrow_through(layers)
        }
    }

    pub(super) fn borrow_of_boxed_object(&self) -> String {
        Self::borrow_through(self.ty.depth_of_references_and_muts() + 1)
    }

    fn ends_in_a_shared_reference(&self) -> bool {
        match self.ty {
            Type::Ref(_, referent) if !referent.is_reference() => true,
            Type::Ref(_, referent) | Type::Mut(_, referent) => {
                Self::of(referent).ends_in_a_shared_reference()
            }
            _ => false,
        }
    }

    fn borrow_through(layers: usize) -> String {
        format!("&{}", "*".repeat(layers))
    }
}

#[cfg(test)]
mod tests {
    use super::IndexedElement;
    use crate::types::Type;

    struct ElementFixture;

    impl ElementFixture {
        fn stacks() -> [(Type, &'static str, &'static str); 8] {
            let (shared, mutable) = (Type::shared, Type::mutable);
            [
                (Type::bool(), "&", "&*"),
                (shared(Type::bool()), "", "&**"),
                (mutable(Type::bool()), "&*", "&**"),
                (shared(shared(Type::bool())), "*", "&***"),
                (mutable(shared(Type::bool())), "*", "&***"),
                (shared(mutable(Type::bool())), "&**", "&***"),
                (mutable(mutable(Type::bool())), "&**", "&***"),
                (shared(mutable(shared(Type::bool()))), "**", "&****"),
            ]
        }
    }

    #[test]
    fn a_borrow_dereferences_every_reference_layer() {
        for (ty, borrow, _) in ElementFixture::stacks() {
            assert_eq!(
                IndexedElement::of(&ty).borrow_beneath_references(),
                borrow,
                "{ty:?}"
            );
        }
    }

    #[test]
    fn a_boxed_object_is_one_dereference_beneath_the_references() {
        for (ty, _, borrow) in ElementFixture::stacks() {
            assert_eq!(
                IndexedElement::of(&ty).borrow_of_boxed_object(),
                borrow,
                "{ty:?}"
            );
        }
    }

    #[test]
    fn the_type_beneath_the_references_is_the_same_for_every_stack() {
        for (ty, _, _) in ElementFixture::stacks() {
            assert_eq!(
                IndexedElement::of(&ty).beneath_references(),
                &Type::bool(),
                "{ty:?}"
            );
        }
    }
}
