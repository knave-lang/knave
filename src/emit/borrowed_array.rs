use super::argument_role::ArgumentRole;
use super::fragment::{Code, Fragment, Precedence};
use crate::core::{ParsedTemplate, Piece};

pub struct BorrowedArray<'a> {
    code: &'a Code,
}

impl<'a> BorrowedArray<'a> {
    const BORROWING_METHODS: [&'static str; 9] = [
        "contains", "first", "get", "is_empty", "iter", "join", "last", "len", "windows",
    ];
    const FULL_RANGE_INDEX: &'static str = "[..]";
    const ITERATING_METHOD: &'static str = "into_iter";

    pub fn new(code: &'a Code) -> Self {
        Self { code }
    }

    pub fn serves_as_slice_in(template: &ParsedTemplate, argument: usize) -> bool {
        let pieces = template.pieces();
        template.indexes(argument)
            || pieces
                .iter()
                .enumerate()
                .filter(|(_, piece)| piece.is_placeholder_of(argument))
                .all(|(position, _)| Self::is_received_as_slice(pieces.get(position + 1)))
    }

    fn is_received_as_slice(next: Option<&Piece>) -> bool {
        let Some(Piece::Literal(member)) = next else {
            return false;
        };
        ArgumentRole::method_name(member.trim_start())
            .is_some_and(|name| name == Self::ITERATING_METHOD || Self::is_borrowing(name))
    }

    pub fn as_receiver_of(&self, member: &str) -> Option<Code> {
        let borrows = ArgumentRole::method_name(member).is_some_and(Self::is_borrowing);
        if !borrows || !self.is_one_borrow() {
            return None;
        }
        Some(Code {
            fragments: Fragment::without_prefix(&self.code.fragments, Self::without_borrow)?,
            precedence: Precedence::Atom,
            bare_struct_literal: false,
        })
    }

    pub fn cast_to(&self, slice: &str) -> Code {
        self.followed_by(&format!(" as {slice}"), Precedence::Operator)
    }

    pub fn sliced(&self) -> Code {
        self.followed_by(Self::FULL_RANGE_INDEX, Precedence::Prefix)
    }

    fn followed_by(&self, suffix: &str, precedence: Precedence) -> Code {
        Code::joined_outside_delimiters(
            vec![self.code.clone(), Code::atom(suffix.to_string())],
            precedence,
        )
    }

    pub fn is_array(&self) -> bool {
        let text = self.code.text();
        self.is_one_borrow()
            && !text.ends_with(Self::FULL_RANGE_INDEX)
            && Self::without_borrow(&text).is_some()
    }

    fn is_one_borrow(&self) -> bool {
        self.code.precedence == Precedence::Prefix && self.code.text().ends_with(']')
    }

    fn is_borrowing(method: &str) -> bool {
        Self::BORROWING_METHODS.contains(&method)
    }

    fn without_borrow(text: &str) -> Option<&str> {
        text.strip_prefix('&')
            .filter(|array| array.starts_with('['))
    }
}

#[cfg(test)]
mod tests {
    use super::BorrowedArray;
    use crate::core::ParsedTemplate;
    use crate::emit::fragment::{Code, Precedence};

    struct ArrayFixture;

    impl ArrayFixture {
        fn receiver(text: &str, member: &str) -> Option<String> {
            BorrowedArray::new(&Code::with(text, Precedence::Prefix))
                .as_receiver_of(member)
                .map(|code| code.text())
        }

        fn is_array(text: &str, precedence: Precedence) -> bool {
            BorrowedArray::new(&Code::with(text, precedence)).is_array()
        }

        fn serves_as_slice_in(template: &str) -> bool {
            let template = ParsedTemplate::parse(template).expect("the template parses");
            BorrowedArray::serves_as_slice_in(&template, 0)
        }
    }

    #[test]
    fn a_method_that_borrows_takes_the_array_itself() {
        for method in BorrowedArray::BORROWING_METHODS {
            assert_eq!(
                ArrayFixture::receiver("&[a, b]", &format!(".{method}()")),
                Some("[a, b]".into()),
                "{method}"
            );
        }
    }

    #[test]
    fn a_method_not_known_to_borrow_takes_the_borrow() {
        for member in [
            ".into_iter()",
            ".into()",
            ".max(",
            ".min(",
            ".clamp(",
            ".clone()",
        ] {
            assert_eq!(ArrayFixture::receiver("&[a, b]", member), None, "{member}");
        }
    }

    #[test]
    fn a_method_whose_name_only_starts_like_a_borrowing_one_takes_the_borrow() {
        for member in [".iter_owned()", ".length()", ".get_all()"] {
            assert_eq!(ArrayFixture::receiver("&[a, b]", member), None, "{member}");
        }
    }

    #[test]
    fn a_cast_of_a_borrowed_array_keeps_its_borrow() {
        let cast = Code::with("&[] as &[Never]", Precedence::Operator);
        assert!(BorrowedArray::new(&cast).as_receiver_of(".len()").is_none());
    }

    #[test]
    fn an_index_takes_the_borrow() {
        assert_eq!(ArrayFixture::receiver("&[a, b]", "[0]"), None);
    }

    #[test]
    fn only_a_borrowed_array_loses_its_borrow() {
        for text in ["&a", "*[a]", "&[a].len()", "&a[0]"] {
            assert_eq!(ArrayFixture::receiver(text, ".len()"), None, "{text}");
        }
    }

    #[test]
    fn a_borrowed_array_becomes_a_slice_by_a_cast_or_an_index() {
        let code = Code::with("&[a, b]", Precedence::Prefix);
        let array = BorrowedArray::new(&code);
        assert!(array.is_array());
        assert_eq!(array.cast_to("&[Light]").text(), "&[a, b] as &[Light]");
        assert_eq!(array.sliced().text(), "&[a, b][..]");
    }

    #[test]
    fn code_that_is_no_borrowed_array_is_not_one() {
        for text in ["&a", "&a[0]", "&[a].len()", "*[a]", "&[a, b][..]"] {
            assert!(!ArrayFixture::is_array(text, Precedence::Prefix), "{text}");
        }
        assert!(!ArrayFixture::is_array(
            "&[] as &[Never]",
            Precedence::Operator
        ));
    }

    #[test]
    fn an_index_or_a_method_that_reads_items_takes_an_array_for_its_slice() {
        for template in ["{0}[{1}]", "{0}.len()", "{0} .iter()", "{0}.into_iter()"] {
            assert!(ArrayFixture::serves_as_slice_in(template), "{template}");
        }
    }

    #[test]
    fn every_other_use_needs_the_slice_itself() {
        for template in [
            "{0}",
            "Some({0})",
            "{0}.max({1})",
            "{0} == {1}",
            "({0}.len(), {0})",
        ] {
            assert!(!ArrayFixture::serves_as_slice_in(template), "{template}");
        }
    }
}
