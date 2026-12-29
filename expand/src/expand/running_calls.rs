use super::located_places::LocatedPlaces;
use crate::reader::{Form, FormWriter};
use crate::scope::Scope;
use crate::source::Span;

#[derive(Default)]
pub(super) struct RunningCalls {
    calls: Vec<RunningCall>,
}

struct RunningCall {
    introduction: Scope,
    located: LocatedPlaces,
}

impl RunningCalls {
    pub fn enter(&mut self, introduction: Scope) {
        self.calls.push(RunningCall {
            introduction,
            located: LocatedPlaces::default(),
        });
    }

    pub fn leave(&mut self) -> LocatedPlaces {
        self.calls
            .pop()
            .expect("a call leaves after it enters")
            .located
    }

    pub fn claimed(&self, mut form: Form) -> Form {
        if let Some(running) = self.introduction() {
            FormWriter::claim(&mut form, running);
        }
        form
    }

    pub fn introduction(&self) -> Option<Scope> {
        self.calls.last().map(|call| call.introduction)
    }

    pub fn keep_place(&mut self, place: Span) {
        if let Some(call) = self.calls.last_mut() {
            call.located.record(place);
        }
    }

    pub fn absorb(&mut self, inner: LocatedPlaces) {
        if let Some(call) = self.calls.last_mut() {
            call.located.absorb(inner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RunningCalls;
    use crate::scope::{ScopeKind, Scopes};
    use crate::source::{SourceId, Span};

    struct RunningFixture;

    impl RunningFixture {
        fn place() -> Span {
            Span::new(SourceId::new(0), 3..5)
        }

        fn entered() -> RunningCalls {
            let mut calls = RunningCalls::default();
            calls.enter(Scopes::default().fresh(ScopeKind::Introduction));
            calls
        }
    }

    #[test]
    fn a_call_leaves_with_the_places_it_kept() {
        let mut calls = RunningFixture::entered();
        calls.keep_place(RunningFixture::place());
        assert!(calls.leave().holds(RunningFixture::place()));
    }

    #[test]
    fn a_running_call_absorbs_the_places_of_a_call_it_expanded() {
        let mut calls = RunningFixture::entered();
        let mut inner = RunningFixture::entered();
        inner.keep_place(RunningFixture::place());
        calls.absorb(inner.leave());
        assert!(calls.leave().holds(RunningFixture::place()));
    }

    #[test]
    fn no_call_runs_outside_a_macro_call() {
        let mut calls = RunningCalls::default();
        calls.keep_place(RunningFixture::place());
        calls.absorb(RunningFixture::entered().leave());
        assert_eq!(calls.introduction(), None);
    }
}
