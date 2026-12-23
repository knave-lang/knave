use super::argument_role::ArgumentRole;
use super::fragment::{Code, Fragment, Precedence};

pub struct BorrowedArray<'a> {
    code: &'a Code,
}

impl<'a> BorrowedArray<'a> {
    const BORROWING_METHODS: [&'static str; 9] = [
        "contains", "first", "get", "is_empty", "iter", "join", "last", "len", "windows",
    ];

    pub fn new(code: &'a Code) -> Self {
        Self { code }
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
    use crate::emit::fragment::{Code, Precedence};

    struct ArrayFixture;

    impl ArrayFixture {
        fn receiver(text: &str, member: &str) -> Option<String> {
            BorrowedArray::new(&Code::with(text, Precedence::Prefix))
                .as_receiver_of(member)
                .map(|code| code.text())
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
}
