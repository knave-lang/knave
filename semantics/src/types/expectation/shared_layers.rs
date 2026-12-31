use crate::types::ty::Type;

pub(in crate::types) struct SharedLayers<'t> {
    outermost: &'t Type,
}

impl<'t> SharedLayers<'t> {
    pub(in crate::types) fn of(outermost: &'t Type) -> Self {
        Self { outermost }
    }

    pub(in crate::types) fn cover(&self, covered: &Type) -> bool {
        match self.outermost {
            Type::Ref(_, referent) => {
                **referent == *covered || SharedLayers::of(referent).cover(covered)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SharedLayers;
    use crate::types::ty::Type;

    #[test]
    fn shared_layers_cover_each_type_beneath_them() {
        let twice = Type::shared(Type::str_ref());
        assert!(SharedLayers::of(&twice).cover(&Type::str_ref()));
        assert!(SharedLayers::of(&Type::shared(twice)).cover(&Type::str_ref()));
    }

    #[test]
    fn shared_layers_cover_neither_their_own_type_nor_another() {
        let twice = Type::shared(Type::str_ref());
        assert!(!SharedLayers::of(&twice).cover(&twice));
        assert!(!SharedLayers::of(&twice).cover(&Type::unit()));
    }

    #[test]
    fn a_mutable_reference_ends_the_shared_layers() {
        let changed = Type::mutable(Type::str_ref());
        assert!(!SharedLayers::of(&changed).cover(&Type::str_ref()));
    }
}
