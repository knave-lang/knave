use super::written_use::WrittenUse;
use crate::expand::type_note::TypeNote;
use crate::reader::{Form, FormKind, Symbol};
use crate::scope::Phase;
use crate::source::Span;

#[derive(Default)]
pub(in crate::expand) struct NameContext {
    pub(in crate::expand) type_note: TypeNote,
    pub(in crate::expand) latest_call: LatestCall,
    latest_body_item: Option<Form>,
}

impl NameContext {
    pub(in crate::expand) fn of_trial() -> Self {
        Self {
            type_note: TypeNote::default(),
            latest_call: LatestCall::OnTrial,
            latest_body_item: None,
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

#[derive(Default)]
pub(in crate::expand) enum LatestCall {
    #[default]
    Unrecorded,
    InMacroCode(Form),
    OnTrial,
}

impl LatestCall {
    pub(in crate::expand) fn record(&mut self, call: &Form, phase: Phase) {
        if phase == Phase::CompileTime && !self.is_on_trial() {
            *self = Self::InMacroCode(call.clone());
        }
    }

    pub(in crate::expand) fn is_on_trial(&self) -> bool {
        matches!(self, Self::OnTrial)
    }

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
    use super::LatestCall;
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
            Form::new(FormKind::List(vec![head]), span)
        }

        fn records(mut latest_call: LatestCall, phase: Phase) -> bool {
            latest_call.record(&Self::calling("fsum"), phase);
            let named = latest_call.form_naming(&Symbol::new("fsum"), Self::span());
            named.as_list().is_some()
        }
    }

    #[test]
    fn a_call_in_macro_code_is_found_by_the_name_it_calls() {
        assert!(CallFixture::records(
            LatestCall::Unrecorded,
            Phase::CompileTime
        ));
    }

    #[test]
    fn a_call_in_the_program_is_not_recorded() {
        assert!(!CallFixture::records(
            LatestCall::Unrecorded,
            Phase::Runtime
        ));
    }

    #[test]
    fn a_call_on_trial_is_not_recorded() {
        assert!(!CallFixture::records(
            LatestCall::OnTrial,
            Phase::CompileTime
        ));
    }

    #[test]
    fn another_name_finds_no_call() {
        let latest_call = LatestCall::InMacroCode(CallFixture::calling("fsum"));
        let named = latest_call.form_naming(&Symbol::new("x"), CallFixture::span());
        assert_eq!(named.as_symbol(), Some(&Symbol::new("x")));
    }
}
