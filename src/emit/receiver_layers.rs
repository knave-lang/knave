use super::trait_receiver::PathReceiver;
use crate::core::ReferenceKind;
use crate::types::Type;

pub(super) struct ReceiverLayers<'t> {
    ty: &'t Type,
}

impl<'t> ReceiverLayers<'t> {
    pub(super) fn of(ty: &'t Type) -> Self {
        Self { ty }
    }

    pub(super) fn borrow(&self, kind: ReferenceKind, receiver: PathReceiver) -> String {
        match receiver {
            PathReceiver::Implementor => self.borrow_of_implementor(kind),
            PathReceiver::BoxedObject => self.borrow_of_boxed_object(kind),
        }
    }

    pub(super) fn are_nested(&self) -> bool {
        self.ty.depth_of_references_and_muts() > 1
    }

    pub(super) fn implementor(&self) -> &'t Type {
        match self.ty {
            Type::Ref(_, referent) | Type::Mut(_, referent) => Self::of(referent).implementor(),
            implementor => implementor,
        }
    }

    fn borrow_of_implementor(&self, kind: ReferenceKind) -> String {
        let layers = self.ty.depth_of_references_and_muts();
        if self.ends_in_the_borrow(kind) {
            "*".repeat(layers - 1)
        } else {
            Self::borrow_through(layers, kind)
        }
    }

    fn borrow_of_boxed_object(&self, kind: ReferenceKind) -> String {
        Self::borrow_through(self.ty.depth_of_references_and_muts() + 1, kind)
    }

    fn ends_in_the_borrow(&self, kind: ReferenceKind) -> bool {
        match (self.ty, kind) {
            (Type::Ref(_, referent), ReferenceKind::Shared) if !referent.is_reference() => true,
            (Type::Mut(_, referent), ReferenceKind::Mutable) if !referent.is_reference() => true,
            (Type::Ref(_, referent) | Type::Mut(_, referent), _) => {
                Self::of(referent).ends_in_the_borrow(kind)
            }
            _ => false,
        }
    }

    fn borrow_through(layers: usize, kind: ReferenceKind) -> String {
        let borrow = match kind {
            ReferenceKind::Mutable => "&mut ",
            ReferenceKind::Shared => "&",
        };
        format!("{borrow}{}", "*".repeat(layers))
    }
}

#[cfg(test)]
mod tests {
    use super::ReceiverLayers;
    use crate::core::ReferenceKind;
    use crate::types::Type;

    struct LayersFixture;

    impl LayersFixture {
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
        for (ty, borrow, _) in LayersFixture::stacks() {
            let layers = ReceiverLayers::of(&ty);
            assert_eq!(
                layers.borrow_of_implementor(ReferenceKind::Shared),
                borrow,
                "{ty:?}"
            );
        }
    }

    #[test]
    fn a_boxed_object_is_one_dereference_beneath_the_references() {
        for (ty, _, borrow) in LayersFixture::stacks() {
            let layers = ReceiverLayers::of(&ty);
            assert_eq!(
                layers.borrow_of_boxed_object(ReferenceKind::Shared),
                borrow,
                "{ty:?}"
            );
        }
    }

    #[test]
    fn a_mutable_borrow_ends_in_the_innermost_mutable_reference() {
        let mutable = Type::mutable;
        for (ty, borrow, boxed) in [
            (Type::bool(), "&mut ", "&mut *"),
            (mutable(Type::bool()), "", "&mut **"),
            (mutable(mutable(Type::bool())), "*", "&mut ***"),
        ] {
            let layers = ReceiverLayers::of(&ty);
            let kind = ReferenceKind::Mutable;
            assert_eq!(layers.borrow_of_implementor(kind), borrow, "{ty:?}");
            assert_eq!(layers.borrow_of_boxed_object(kind), boxed, "{ty:?}");
        }
    }

    #[test]
    fn the_implementor_beneath_the_references_is_the_same_for_every_stack() {
        for (ty, _, _) in LayersFixture::stacks() {
            assert_eq!(
                ReceiverLayers::of(&ty).implementor(),
                &Type::bool(),
                "{ty:?}"
            );
        }
    }

    #[test]
    fn layers_are_nested_from_the_second_one() {
        for (ty, nested) in [
            (Type::bool(), false),
            (Type::shared(Type::bool()), false),
            (Type::shared(Type::mutable(Type::bool())), true),
        ] {
            assert_eq!(ReceiverLayers::of(&ty).are_nested(), nested, "{ty:?}");
        }
    }
}
