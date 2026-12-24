use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lifetime {
    Elided,
    Written(BindingId),
}

impl Lifetime {
    pub fn written(binding: BindingId) -> Self {
        Self::Written(binding)
    }

    pub fn or_elided(self, elided: Self) -> Self {
        match self {
            Self::Elided => elided,
            Self::Written(_) => self,
        }
    }
}
