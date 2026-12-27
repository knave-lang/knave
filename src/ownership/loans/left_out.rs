use super::argument_passing::Passing;
use super::holdings::Holdings;
use super::lender::Lender;
use super::passed_argument::PassedArgument;
use super::passed_holdings::PassedHoldings;

pub struct LeftOut;

impl Passing for LeftOut {
    fn reaches_the_emitted_rust(&self) -> bool {
        false
    }

    fn takes_the_place(&self) -> bool {
        false
    }

    fn pass(&self, _argument: PassedArgument<'_>, _lender: &mut Lender<'_>) -> PassedHoldings {
        PassedHoldings::kept(Holdings::default())
    }
}
