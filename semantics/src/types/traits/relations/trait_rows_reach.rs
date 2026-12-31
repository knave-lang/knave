use crate::types::fields::FieldRows;
use crate::types::traits::LoweredRows;

pub struct TraitRowsReach(Lowering);

enum Lowering {
    Unreached,
    Lowered(LoweredRows),
    OnFirstQuery(FieldRows),
}

impl TraitRowsReach {
    const LEFT_OUT: &'static str = "the trait reach left out a trait the program uses";

    pub fn unreached() -> Self {
        Self(Lowering::Unreached)
    }

    pub fn lowered(rows: LoweredRows) -> Self {
        Self(Lowering::Lowered(rows))
    }

    pub(in crate::types) fn of_field(rows: FieldRows) -> Self {
        Self(Lowering::OnFirstQuery(rows))
    }

    pub fn get(&self) -> Option<&LoweredRows> {
        match &self.0 {
            Lowering::Unreached => None,
            Lowering::Lowered(rows) => Some(rows),
            Lowering::OnFirstQuery(rows) => Some(rows.lowered()),
        }
    }

    pub fn reached(&self) -> &LoweredRows {
        self.get().expect(Self::LEFT_OUT)
    }

    pub fn reached_mut(&mut self) -> &mut LoweredRows {
        let Lowering::Lowered(rows) = &mut self.0 else {
            panic!("{}", Self::LEFT_OUT);
        };
        rows
    }

    pub fn assert_reached(&self) {
        self.reached();
    }
}

#[cfg(test)]
mod tests {
    use super::TraitRowsReach;
    use crate::types::traits::lowered_rows::LoweredRows;

    struct RowsFixture;

    impl RowsFixture {
        fn lowered() -> TraitRowsReach {
            TraitRowsReach::lowered(LoweredRows::new(Vec::new(), Vec::new()))
        }
    }

    #[test]
    fn lowered_rows_pass_the_reach_assertion() {
        let mut rows = RowsFixture::lowered();
        rows.assert_reached();
        assert!(rows.get().is_some());
        assert!(rows.reached_mut().implementors().is_empty());
    }

    #[test]
    fn unreached_rows_have_nothing_to_get() {
        assert!(TraitRowsReach::unreached().get().is_none());
    }

    #[test]
    #[should_panic(expected = "the trait reach left out a trait the program uses")]
    fn unreached_rows_fail_the_reach_assertion() {
        TraitRowsReach::unreached().assert_reached();
    }

    #[test]
    #[should_panic(expected = "the trait reach left out a trait the program uses")]
    fn unreached_rows_refuse_a_write() {
        TraitRowsReach::unreached().reached_mut();
    }
}
