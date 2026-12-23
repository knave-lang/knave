use super::slice_place::SlicePlace;
use crate::core::ParsedTemplate;

pub(super) struct CastArray<'t> {
    template: &'t str,
    array: &'t str,
}

impl<'t> CastArray<'t> {
    const CAST_TO_AN_UNNAMED_SLICE: &'static str = " as &[_]";
    const BORROW: char = '&';

    pub(super) fn of(template: &'t str) -> Option<Self> {
        let array = template.strip_suffix(Self::CAST_TO_AN_UNNAMED_SLICE)?;
        Self::is_borrowed_array(array).then_some(Self { template, array })
    }

    fn is_borrowed_array(text: &str) -> bool {
        ParsedTemplate::parse(text).is_ok_and(|parsed| {
            let operation = parsed.operation();
            let expression = operation.expression();
            expression.is_ok_and(|expression| expression.borrowed_items().is_some())
        })
    }

    pub(super) fn text_at(&self, place: SlicePlace) -> &'t str {
        match place {
            SlicePlace::BorrowingReceiver => self.array.trim_start_matches(Self::BORROW),
            SlicePlace::Expected => self.array,
            SlicePlace::Inferred => self.template,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CastArray;
    use crate::emit::slice_place::SlicePlace;

    #[test]
    fn an_array_leaves_out_its_cast_only_where_rust_needs_none() {
        let array = CastArray::of("&[{0}, {1}] as &[_]").expect("the template is a cast");
        assert_eq!(array.text_at(SlicePlace::BorrowingReceiver), "[{0}, {1}]");
        assert_eq!(array.text_at(SlicePlace::Expected), "&[{0}, {1}]");
        assert_eq!(array.text_at(SlicePlace::Inferred), "&[{0}, {1}] as &[_]");
    }

    #[test]
    fn only_a_borrowed_array_cast_to_an_unnamed_slice_is_a_cast_array() {
        for template in [
            "&[{0}]",
            "&[{0}] as &[i64]",
            "&[{0}] as &[{item}]",
            "&[{0}] as &[_; 1]",
            "{0} as &[_]",
            "&mut [{0}] as &[_]",
            "f(&[{0}] as &[_])",
            "{0} as &[_], &[{1}] as &[_]",
        ] {
            assert!(CastArray::of(template).is_none(), "{template}");
        }
    }
}
