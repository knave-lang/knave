use super::holdings::{Holdings, OutermostLayer};
use crate::types::Type;

pub struct LentOwner {
    behind_a_reference: bool,
    held: Holdings,
}

impl LentOwner {
    pub fn new(ty: &Type, held: Holdings) -> Self {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) if matches!(**inner, Type::Ref(..)) => {
                Self::new(inner, held.referent())
            }
            _ => Self {
                behind_a_reference: ty.is_reference(),
                held,
            },
        }
    }

    pub fn without_its_contents(self) -> Self {
        let held = if self.behind_a_reference {
            Holdings::from(OutermostLayer(&self.held))
        } else {
            Holdings::default()
        };
        Self { held, ..self }
    }

    pub fn held(self) -> Holdings {
        self.held
    }

    pub fn held_by_a_borrow(self) -> Holdings {
        if self.behind_a_reference {
            self.held
        } else {
            self.held.within()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LentOwner;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::types::Type;

    struct OwnerFixture;

    impl OwnerFixture {
        fn reference_loan() -> Holdings {
            Holdings::from(LoanId::new(1))
        }

        fn contents_loan() -> Holdings {
            Holdings::from(LoanId::new(2))
        }

        fn behind_a_reference() -> LentOwner {
            LentOwner::new(
                &Type::shared(Type::unit()),
                Self::reference_loan().merged(Self::contents_loan().within()),
            )
        }
    }

    #[test]
    fn an_owner_behind_a_reference_lends_under_the_loan_of_that_reference() {
        let held = OwnerFixture::reference_loan().merged(OwnerFixture::contents_loan().within());
        assert_eq!(OwnerFixture::behind_a_reference().held_by_a_borrow(), held);
        assert_eq!(
            OwnerFixture::behind_a_reference()
                .without_its_contents()
                .held(),
            OwnerFixture::reference_loan()
        );
    }

    #[test]
    fn an_owned_value_holds_its_contents_beneath_a_borrow() {
        let owned = || LentOwner::new(&Type::unit(), OwnerFixture::contents_loan());
        assert_eq!(
            owned().held_by_a_borrow(),
            OwnerFixture::contents_loan().within()
        );
        assert_eq!(owned().without_its_contents().held(), Holdings::default());
    }

    #[test]
    fn a_reference_to_a_shared_reference_lends_under_the_inner_one() {
        let held = Holdings::from(LoanId::new(3)).merged(OwnerFixture::reference_loan().within());
        let twice = LentOwner::new(&Type::mutable(Type::shared(Type::unit())), held);
        assert_eq!(twice.held_by_a_borrow(), OwnerFixture::reference_loan());
    }
}
