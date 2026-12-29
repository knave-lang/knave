use std::rc::Rc;

use super::call_sites::CallSites;
use super::linked_leaf::LinkedLeaf;
use crate::core::{Native as NativeClause, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::run::natives::{Native, NativeRefusal, NativeSignature, NativeTable};
use crate::run::problems::{RunProblems, UninterpretedForm};
use crate::source::Span;
use crate::types::{SyntheticTemplate, Type, TypedProgram};

pub struct TemplateLinker<'p> {
    program: &'p TypedProgram,
    sites: CallSites,
}

impl<'p> TemplateLinker<'p> {
    pub fn new(program: &'p TypedProgram, sites: CallSites) -> Self {
        Self { program, sites }
    }

    pub fn link(
        &self,
        template: &Rc<RustTemplate>,
        ty: &Type,
        span: Span,
    ) -> Result<LinkedLeaf, Diagnostic> {
        let signature = Self::signature(ty);
        let span = self.sites.reported(span);
        match &template.native {
            Some(clause) => (self.native(clause, template, &signature))
                .map(LinkedLeaf::Native)
                .map_err(|refusal| Self::refused(clause.name(), refusal, span)),
            None if self.is_text_view(template, &signature) => Ok(LinkedLeaf::TextView),
            None => Err(RunProblems::uninterpreted(Self::form_of(template), span)),
        }
    }

    fn signature(ty: &Type) -> NativeSignature {
        match ty {
            Type::Function(_, parameters, result) => NativeSignature {
                parameters: parameters.clone(),
                result: (**result).clone(),
            },
            constant => NativeSignature {
                parameters: Vec::new(),
                result: constant.clone(),
            },
        }
    }

    fn native(
        &self,
        clause: &NativeClause,
        template: &RustTemplate,
        signature: &NativeSignature,
    ) -> Result<Native, NativeRefusal> {
        (self.program.templates.borrows.inline()).read(template, |registered| {
            registered.read(Err(NativeRefusal::OtherTemplate), |parsed, _| {
                NativeTable::native(clause.name(), parsed, signature)
            })
        })
    }

    fn refused(name: &str, refusal: NativeRefusal, span: Span) -> Diagnostic {
        match refusal {
            NativeRefusal::UnknownName => RunProblems::unknown_native(name, span),
            NativeRefusal::OtherTypes => RunProblems::native_of_other_types(name, span),
            NativeRefusal::OtherTemplate => RunProblems::native_of_other_template(name, span),
        }
    }

    fn is_text_view(&self, template: &Rc<RustTemplate>, signature: &NativeSignature) -> bool {
        let views = self.program.declarations.types().text_views();
        (signature.parameters.first()).is_some_and(|lent| views.embeds_view(lent, template))
    }

    fn form_of(template: &RustTemplate) -> UninterpretedForm {
        if SyntheticTemplate::builds(template) {
            UninterpretedForm::SYNTHETIC_TEMPLATE
        } else {
            UninterpretedForm::RUST_TEMPLATE
        }
    }
}
