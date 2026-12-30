use crate::ownership::lent_text_origin::LentTextOrigin;
use crate::ownership::place_read::PlaceRead;
use crate::ownership::text::reaching_text::ReachingText;

pub struct RefusedValue<'p> {
    pub arriving: ReachingText,
    pub origin: LentTextOrigin<'p>,
}

impl<'p> RefusedValue<'p> {
    pub fn shown(&self) -> String {
        match (&self.origin, self.read()) {
            (LentTextOrigin::Inside(_), _) => {
                format!("the text inside this value is {}", self.kind())
            }
            (_, Some(read)) => format!("`{}` is {}", read.written, self.kind()),
            _ => format!("this value is {}", self.kind()),
        }
    }

    fn read(&self) -> Option<&PlaceRead<'p>> {
        match &self.origin {
            LentTextOrigin::User(read) => read.as_ref(),
            _ => None,
        }
    }

    fn kind(&self) -> String {
        if (self.arriving).holds(ReachingText::LENT.with(ReachingText::LENT_MIXED)) {
            match self.read().and_then(|read| read.field_owner) {
                Some(owner) => format!("a reference to `{owner}`'s text"),
                None => "a reference to text".to_string(),
            }
        } else if self.arriving.is_short_lived() || matches!(self.origin, LentTextOrigin::Call) {
            "a view of text".to_string()
        } else {
            "literal text".to_string()
        }
    }
}
