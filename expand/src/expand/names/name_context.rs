use super::written_use::WrittenUse;
use crate::diagnostic::Diagnostic;
use crate::expand::type_note::TypeNote;
use crate::reader::{Form, FormKind, Symbol};
use crate::scope::Phase;
use crate::source::Span;

#[derive(Clone, Default)]
pub(in crate::expand) struct NameContext {
    type_note: TypeNote,
    latest_call: LatestCall,
    latest_body_item: Option<Form>,
    lowering: LoweringPurpose,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum LoweringPurpose {
    #[default]
    Program,
    Trial,
}

impl NameContext {
    pub(in crate::expand) fn enter_trial(&mut self) {
        *self = Self {
            lowering: LoweringPurpose::Trial,
            ..Self::default()
        };
    }

    pub(in crate::expand) fn is_on_trial(&self) -> bool {
        self.lowering == LoweringPurpose::Trial
    }

    pub(in crate::expand) fn noted_once(
        &mut self,
        unbound: Diagnostic,
        type_name: Option<&Symbol>,
    ) -> Diagnostic {
        self.type_note.noted(unbound, type_name)
    }

    pub(in crate::expand) fn replace_type_note(&mut self, note: TypeNote) -> TypeNote {
        std::mem::replace(&mut self.type_note, note)
    }

    pub(in crate::expand) fn record_call(&mut self, call: &Form, phase: Phase) {
        if phase == Phase::CompileTime {
            self.latest_call = LatestCall::InMacroCode(call.clone());
        }
    }

    pub(in crate::expand) fn record_body_item(&mut self, item: &Form, phase: Phase) {
        if phase == Phase::CompileTime {
            self.latest_body_item = Some(item.clone());
        }
    }

    pub(in crate::expand) fn use_of(&self, unknown: &Symbol, span: Span) -> WrittenUse {
        let form = self.latest_call.form_naming(unknown, span);
        if self.is_latest_body_item(&form) {
            WrittenUse::BodyItem(form)
        } else {
            WrittenUse::Expression(form)
        }
    }

    fn is_latest_body_item(&self, form: &Form) -> bool {
        self.latest_body_item
            .as_ref()
            .is_some_and(|item| item.is_same_form(form))
    }
}

#[derive(Clone, Default)]
enum LatestCall {
    #[default]
    Unrecorded,
    InMacroCode(Form),
}

impl LatestCall {
    fn form_naming(&self, unknown: &Symbol, span: Span) -> Form {
        self.calling(unknown)
            .unwrap_or_else(|| Form::new(FormKind::Symbol(unknown.clone()), span))
    }

    fn calling(&self, name: &Symbol) -> Option<Form> {
        let Self::InMacroCode(call) = self else {
            return None;
        };
        let head = call.as_list()?.first()?.as_symbol()?;
        (head == name).then(|| call.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::NameContext;
    use crate::reader::{Form, FormKind, Symbol};
    use crate::scope::Phase;
    use crate::source::{SourceId, Span};

    struct CallFixture;

    impl CallFixture {
        fn span() -> Span {
            Span::new(SourceId::new(0), 0..0)
        }

        fn calling(name: &str) -> Form {
            let span = Self::span();
            let head = Form::new(FormKind::Symbol(Symbol::new(name)), span);
            Form::new(FormKind::List(vec![head].into()), span)
        }

        fn form_naming(name: &str, phase: Phase) -> Form {
            let mut context = NameContext::default();
            context.record_call(&Self::calling("fsum"), phase);
            let written = context.use_of(&Symbol::new(name), Self::span());
            written.form().clone()
        }
    }

    #[test]
    fn a_call_in_macro_code_is_found_by_the_name_it_calls() {
        let form = CallFixture::form_naming("fsum", Phase::CompileTime);
        assert!(form.as_list().is_some());
    }

    #[test]
    fn a_call_in_the_program_is_not_recorded() {
        let form = CallFixture::form_naming("fsum", Phase::Runtime);
        assert!(form.as_symbol().is_some());
    }

    #[test]
    fn another_name_finds_no_call() {
        let form = CallFixture::form_naming("x", Phase::CompileTime);
        assert_eq!(form.as_symbol(), Some(&Symbol::new("x")));
    }

    #[test]
    fn a_context_is_on_trial_only_after_it_enters_one() {
        let mut context = NameContext::default();
        assert!(!context.is_on_trial());
        context.enter_trial();
        assert!(context.is_on_trial());
    }
}
