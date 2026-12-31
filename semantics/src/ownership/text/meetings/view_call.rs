use crate::ownership::text::call_target::CallTarget;
use crate::ownership::text::callee_scheme::CalleeScheme;
use crate::ownership::text::representation::Representation;
use crate::ownership::text::template_call::TemplateCall;
use crate::ownership::text::text_value::TextValue;
use crate::source::Span;

pub struct ViewCall<'t> {
    template: TemplateCall<'t>,
}

impl<'t> ViewCall<'t> {
    pub fn new(scheme: CalleeScheme<'t>) -> Self {
        Self {
            template: TemplateCall::new(scheme),
        }
    }
}

impl<'t> CallTarget<'t> for ViewCall<'t> {
    fn scheme(&self) -> &CalleeScheme<'t> {
        self.template.scheme()
    }

    fn writes_text_at(&self, _index: usize) -> bool {
        false
    }

    fn made(
        &self,
        written: Representation,
        arguments: &[TextValue],
        call: Span,
    ) -> Option<TextValue> {
        self.template.made(written, arguments, call)
    }
}
