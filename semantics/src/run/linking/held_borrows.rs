use crate::types::Type;

pub struct HeldBorrows;

impl HeldBorrows {
    pub fn count(ty: &Type) -> usize {
        match ty {
            Type::Mut(_, referent) => 1 + Self::count(referent),
            Type::Ref(_, referent) => Self::count(referent),
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HeldBorrows;
    use crate::types::Type;

    #[test]
    fn a_shared_reference_adds_no_borrow_to_those_of_its_referent() {
        let once = Type::mutable(Type::bool());
        assert_eq!(HeldBorrows::count(&Type::bool()), 0);
        assert_eq!(HeldBorrows::count(&once), 1);
        assert_eq!(HeldBorrows::count(&Type::shared(once.clone())), 1);
        assert_eq!(HeldBorrows::count(&Type::mutable(Type::shared(once))), 2);
    }
}
