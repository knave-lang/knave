use super::user_rust::UserRust;
use crate::types::Type;

pub struct UserRustTypes<'p> {
    user_rust: UserRust<'p>,
}

impl<'p> UserRustTypes<'p> {
    pub fn of(user_rust: UserRust<'p>) -> Self {
        Self { user_rust }
    }

    pub fn occur_in(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(owner, _) if self.user_rust.names_type(*owner))
            || (ty.parts().into_iter()).any(|part| self.occur_in(part))
    }
}
