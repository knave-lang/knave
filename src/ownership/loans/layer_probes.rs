use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_depth::LoanDepth;
use super::probed_value::{ProbedLayer, ProbedValue};
use super::recorded_loan::RecordedLoan;

pub struct LayerProbes {
    pub value: ProbedValue,
}

impl LayerProbes {
    pub fn held(&self, lender: &mut Lender<'_, '_>) -> Holdings {
        (0..LoanDepth::LAYERS)
            .map(|index| {
                let probed = ProbedLayer {
                    value: self.value,
                    depth: LoanDepth::at(index),
                };
                let probe = lender.hold(RecordedLoan::Probe(probed));
                (0..index).fold(probe, |held, _| held.within())
            })
            .fold(Holdings::default(), Holdings::merged)
    }
}
