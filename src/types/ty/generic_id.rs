#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GenericId(u32);

impl GenericId {
    const OPEN_ARGUMENT: u32 = 1 << 31;

    pub fn new(index: usize) -> Self {
        Self(u32::try_from(index).expect("fewer than 2^32 generic parameters"))
    }

    pub(in crate::types) fn of_open_argument(position: usize) -> Self {
        Self(Self::OPEN_ARGUMENT | Self::new(position).0)
    }

    pub(in crate::types) fn open_argument_position(self) -> Option<usize> {
        let is_open_argument = self.0 & Self::OPEN_ARGUMENT != 0;
        is_open_argument.then_some((self.0 & !Self::OPEN_ARGUMENT) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::GenericId;

    #[test]
    fn an_open_argument_keeps_its_position() {
        let argument = GenericId::of_open_argument(3);
        assert_eq!(argument.open_argument_position(), Some(3));
    }

    #[test]
    fn a_declared_generic_has_no_open_argument_position() {
        assert_eq!(GenericId::new(3).open_argument_position(), None);
    }
}
