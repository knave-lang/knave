use crate::ownership::text::retyping::decided_text::DecidedText;
use crate::types::Type;

pub struct ReferenceLayers;

impl ReferenceLayers {
    pub fn restored(decided: &Type, actual: &Type) -> Type {
        if DecidedText::of(decided).is_some() && DecidedText::of(actual).is_some() {
            return Self::held(decided, actual).without_written_lifetimes();
        }
        match (decided, actual) {
            (Type::Ref(lifetime, decided), Type::Ref(_, actual)) => {
                Type::Ref(*lifetime, Box::new(Self::restored(decided, actual)))
            }
            (Type::Named(..), Type::Named(..)) if decided.shares_head_with(actual) => {
                let mut actual = actual.parts().into_iter();
                decided.map_parts(|part| match actual.next() {
                    Some(actual) => Self::restored(part, actual),
                    None => part.clone(),
                })
            }
            _ => decided.clone(),
        }
    }

    fn held<'t>(decided: &'t Type, actual: &'t Type) -> &'t Type {
        let same_text = decided.innermost_referent() == actual.innermost_referent();
        if same_text { actual } else { decided }
    }
}
