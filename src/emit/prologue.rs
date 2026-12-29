use super::fragment::Fragment;
use crate::core::BindingId;

pub(super) enum Prologue {
    Peel {
        binding: BindingId,
        statement: String,
        expression: String,
    },
    Destructure {
        statement: String,
    },
    Assign {
        statement: String,
    },
}

impl Prologue {
    pub(super) fn ahead_of(body: Vec<Fragment>, prologue: &[Self]) -> Vec<Fragment> {
        let mut fragments = Vec::new();
        for entry in prologue {
            fragments.push(Fragment::Newline);
            fragments.push(Fragment::Text(entry.statement().to_string()));
        }
        if !fragments.is_empty() && !matches!(body.first(), Some(Fragment::Newline)) {
            fragments.push(Fragment::Newline);
        }
        fragments.extend(body);
        fragments
    }

    pub(super) fn statement(&self) -> &str {
        match self {
            Prologue::Peel { statement, .. }
            | Prologue::Destructure { statement }
            | Prologue::Assign { statement } => statement,
        }
    }

    pub(super) fn expression_of(&self, binding: BindingId) -> Option<&str> {
        match self {
            Prologue::Peel {
                binding: peeled,
                expression,
                ..
            } if *peeled == binding => Some(expression),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Prologue;
    use crate::emit::fragment::{Code, Fragment};

    struct BodyFixture;

    impl BodyFixture {
        fn text_ahead_of(body: Vec<Fragment>, statements: &[&str]) -> String {
            let prologue: Vec<Prologue> = (statements.iter())
                .map(|statement| Prologue::Assign {
                    statement: statement.to_string(),
                })
                .collect();
            Code::text_of(&Prologue::ahead_of(body, &prologue))
        }

        fn body() -> Fragment {
            Fragment::Text("body".to_string())
        }
    }

    #[test]
    fn puts_each_statement_and_the_body_on_its_own_line() {
        assert_eq!(
            BodyFixture::text_ahead_of(vec![BodyFixture::body()], &["first;", "second;"]),
            "\nfirst;\nsecond;\nbody"
        );
    }

    #[test]
    fn adds_no_blank_line_before_a_body_that_starts_on_its_own_line() {
        assert_eq!(
            BodyFixture::text_ahead_of(vec![Fragment::Newline, BodyFixture::body()], &["first;"]),
            "\nfirst;\nbody"
        );
    }

    #[test]
    fn leaves_a_body_without_statements_as_it_is() {
        assert_eq!(
            BodyFixture::text_ahead_of(vec![BodyFixture::body()], &[]),
            "body"
        );
    }
}
