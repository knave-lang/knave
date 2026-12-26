use super::callee_signature::CalleeSignature;
use super::fixity::Fixity;
use super::template_reading::TemplateReading;
use super::type_flow::TypeFlow;

pub(super) struct TemplateFixity<'c> {
    reading: TemplateReading,
    signature: CalleeSignature<'c>,
}

impl<'c> TemplateFixity<'c> {
    pub(super) fn new(reading: TemplateReading, signature: CalleeSignature<'c>) -> Self {
        Self { reading, signature }
    }

    pub(super) fn is_of_an_operation(&self) -> bool {
        matches!(
            self.reading,
            TemplateReading::Operands | TemplateReading::ResolvedOperand
        )
    }

    pub(super) fn given(&self, arguments: Vec<Fixity>) -> Fixity {
        match self.reading {
            TemplateReading::Unknown | TemplateReading::ResolvedReceiver(_) => Fixity::Unfixed,
            TemplateReading::Operands | TemplateReading::ResolvedOperand => {
                self.computed(arguments)
            }
            TemplateReading::Components
            | TemplateReading::ReceiverAndComponents
            | TemplateReading::IndexedComponents => self.passed(arguments),
        }
    }

    fn computed(&self, operands: Vec<Fixity>) -> Fixity {
        let are_literals = (operands.iter()).all(|operand| *operand == Fixity::FallbackLiteral);
        match self.passed(operands) {
            Fixity::FallbackLiteral if !are_literals => Fixity::Evident,
            Fixity::OpenCall => Fixity::Evident,
            fixity => fixity,
        }
    }

    fn passed(&self, arguments: Vec<Fixity>) -> Fixity {
        (self.signature)
            .with_positions(|positions| TypeFlow::new(positions, arguments).result_fixity())
    }
}
