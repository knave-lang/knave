use super::located_places::LocatedPlaces;
use super::running_calls::RunningCalls;
use crate::reader::Form;
use crate::source::Span;

pub(super) struct Expansion {
    form: Form,
    located: LocatedPlaces,
}

impl Expansion {
    pub fn new(form: Form, located: LocatedPlaces) -> Self {
        Self { form, located }
    }

    pub fn form(&self) -> &Form {
        &self.form
    }

    pub fn placed_at(self, call_site: Span) -> Form {
        let mut form = self.form;
        form.relocate_outside(call_site, &|span| self.located.holds(span));
        form
    }

    pub fn handed_to(self, running: &mut RunningCalls) -> Form {
        running.absorb(self.located);
        self.form
    }
}
