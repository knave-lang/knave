use super::lent_lifetimes::LentLifetimes;
use crate::core::BindingId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeclaredShape<Argument> {
    pub owner: BindingId,
    pub lent: LentLifetimes,
    pub arguments: Vec<Argument>,
}
