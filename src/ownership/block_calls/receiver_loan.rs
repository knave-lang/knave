#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReceiverLoan {
    AsAnyArgument,
    AfterTheArguments,
    BeforeTheArguments,
}
