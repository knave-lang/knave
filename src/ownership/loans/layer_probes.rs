use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_depth::LoanDepth;
use super::probed_layer::ProbedLayer;
use super::probed_value::ProbedValue;
use super::recorded_loan::RecordedLoan;

pub struct LayerProbes {
    value: ProbedValue,
}

impl LayerProbes {
    pub fn of(value: ProbedValue) -> Self {
        Self { value }
    }

    pub fn held(&self, lender: &mut Lender<'_, '_>) -> Holdings {
        (0..LoanDepth::LAYERS)
            .rev()
            .fold(Holdings::default(), |deeper, index| {
                let probed = ProbedLayer {
                    value: self.value,
                    depth: LoanDepth::at(index),
                };
                let probe = lender.hold(RecordedLoan::Probe(probed));
                deeper.within().merged(probe)
            })
    }
}
