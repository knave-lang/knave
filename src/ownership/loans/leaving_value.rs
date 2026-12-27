use super::holdings::Holdings;

pub enum LeavingValue<'h> {
    Used(&'h Holdings),
    Dropped {
        held: &'h Holdings,
        hidden: Holdings,
    },
}
