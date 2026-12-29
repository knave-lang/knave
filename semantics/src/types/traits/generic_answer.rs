use super::candidate_answer::CandidateAnswer;
use crate::types::ty::{Bound, GenericId, Type};

pub struct GenericAnswer<F> {
    answer: F,
}

impl<F: Fn(GenericId, &Bound) -> bool> GenericAnswer<F> {
    pub fn new(answer: F) -> Self {
        Self { answer }
    }
}

impl GenericAnswer<fn(GenericId, &Bound) -> bool> {
    pub fn never() -> Self {
        Self::new(|_, _| false)
    }
}

impl<F: Fn(GenericId, &Bound) -> bool> CandidateAnswer for GenericAnswer<F> {
    fn answer(&self, candidate: &Type, required: &Bound) -> Option<bool> {
        match candidate {
            Type::Generic(generic) => Some((self.answer)(*generic, required)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GenericAnswer;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::traits::CandidateAnswer;
    use crate::types::ty::{Bound, GenericId, Type};

    struct AnswerFixture {
        bound: Bound,
        generic: GenericId,
    }

    impl AnswerFixture {
        fn new() -> Self {
            Self {
                bound: Bound::plain(BindingId::from_index(0)),
                generic: GenericId::new(0),
            }
        }

        fn answer(&self, answer: &impl CandidateAnswer, candidate: &Type) -> Option<bool> {
            answer.answer(candidate, &self.bound)
        }
    }

    #[test]
    fn a_generic_is_answered_by_the_generic_answer() {
        let fixture = AnswerFixture::new();
        let accepting = GenericAnswer::new(|generic, _| generic == fixture.generic);
        let generic = Type::Generic(fixture.generic);
        assert_eq!(fixture.answer(&accepting, &generic), Some(true));
    }

    #[test]
    fn a_type_that_is_not_generic_is_left_to_the_rows() {
        let fixture = AnswerFixture::new();
        let accepting = GenericAnswer::new(|_, _| true);
        let number = Type::Primitive(PrimitiveType::I64);
        assert_eq!(fixture.answer(&accepting, &number), None);
    }

    #[test]
    fn the_never_answer_refuses_every_generic() {
        let fixture = AnswerFixture::new();
        let generic = Type::Generic(fixture.generic);
        assert_eq!(
            fixture.answer(&GenericAnswer::never(), &generic),
            Some(false)
        );
    }
}
