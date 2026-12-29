use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::statement_start::StatementStart;
use super::template_point::TemplatePoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LeadingBlock {
    ArmStart,
    Statement(StatementStart),
    FollowedByADot(TemplatePoint),
    ContinuedAt(TemplatePoint),
}

impl LeadingBlock {
    pub const STATEMENT_START: Self = Self::Statement(StatementStart::Fresh);
    const ABSENT: Self = Self::Statement(StatementStart::Other);
    const BLOCK_END: Lexeme<'static> = Lexeme::Symbol('}');
    const DOT: Lexeme<'static> = Lexeme::Symbol('.');
    const TRY: Lexeme<'static> = Lexeme::Symbol('?');
    const ELSE: Lexeme<'static> = Lexeme::Word("else");
    const CONTINUATIONS: [Lexeme<'static>; 3] = [Self::DOT, Self::TRY, Self::ELSE];

    pub fn before(self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>, end: TemplatePoint) -> Self {
        match self {
            Self::ArmStart if lexeme.starts_a_block_expression() => {
                Self::STATEMENT_START.before(lexeme, trail, end)
            }
            Self::Statement(_) if self.has_ended_a_block(trail) => {
                self.after_the_block(lexeme, end)
            }
            Self::Statement(start) => Self::Statement(start.before(lexeme, trail)),
            Self::FollowedByADot(dot) if lexeme == Self::DOT => Self::ContinuedAt(dot),
            Self::ArmStart | Self::FollowedByADot(_) => Self::ABSENT,
            Self::ContinuedAt(_) => self,
        }
    }

    fn after_the_block(self, lexeme: Lexeme<'_>, end: TemplatePoint) -> Self {
        match lexeme {
            Self::ELSE => self,
            Self::DOT => Self::FollowedByADot(end),
            Self::TRY => Self::ABSENT,
            _ => Self::ContinuedAt(end),
        }
    }

    fn has_ended_a_block(self, trail: &LexemeTrail<'_>) -> bool {
        matches!(self, Self::Statement(start) if start.has_a_block())
            && trail.follows(Self::BLOCK_END)
    }

    pub fn ends_before(self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>) -> bool {
        self.has_ended_a_block(trail) && !Self::CONTINUATIONS.contains(&lexeme)
    }

    pub fn is_an_item(self) -> bool {
        self == Self::Statement(StatementStart::Item)
    }

    pub fn is_continued_before(self, end: TemplatePoint) -> bool {
        matches!(self, Self::ContinuedAt(continuation) if continuation <= end)
    }

    pub fn is_whole_before(self, end: TemplatePoint) -> bool {
        match self {
            Self::Statement(start) => start.has_a_block(),
            Self::ContinuedAt(continuation) => continuation > end,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::owners_fixture::OwnersFixture;

    struct ContinuedFixture;

    impl ContinuedFixture {
        const BODIES: [(&'static str, &'static str); 5] = [
            ("map(|n|", ")"),
            ("|n|", ""),
            ("while", "{{ g(); }}"),
            ("loop {{ match n {{ 0 | 1 if", "=> 1, _ => 2 }} }}"),
            ("loop {{ matches!(n, 0 if", ") }}"),
        ];
    }

    #[test]
    fn a_continued_leading_block_stands_in_parentheses() {
        for block in [
            "if a {{ 1 }} else if b {{ 2 }} else {{ 3 }}",
            "match a {{ 0 => {{ 1 }} _ => 2 }}",
            "unsafe {{ a }}",
            "loop {{ break 1 }}",
            "while a {{ }}",
            "for a in b {{ }}",
            "async {{ 1 }}",
            "async move {{ 1 }}",
            "const {{ 1 }}",
            "'a: {{ 1 }}",
            "{{ 1 }}",
            "dbg! {{ a }}",
            "std::dbg! {{ a }}",
            "::std::dbg! {{ a }}",
            "crate::r#pick! {{ a }}",
        ] {
            for continuation in [
                "+ {0}",
                "[{0}]",
                "as usize + {0}",
                "({0})",
                "..{0}",
                "== a && {0}",
            ] {
                let body = format!("{block} {continuation}");
                for (opening, closing) in ContinuedFixture::BODIES {
                    assert_eq!(
                        OwnersFixture::with_owner(&format!("{opening} {body}{closing}")),
                        format!("{opening} {{{{ let owner; ( {body}) }}}}{closing}")
                    );
                }
            }
        }
    }

    #[test]
    fn a_body_that_rust_reads_as_one_expression_gets_no_parentheses() {
        for body in [
            "if a {{ 1 }} else {{ {0} }}",
            "unsafe {{ {0} }}",
            "{{ a }}.len() + {0}",
            "{{ a }}.b.len() + {0}",
            "match a {{ _ => b }}? + {0}",
            "{{ a }}.or(Row {{ b }}) + {0}",
            "r#match + {{ a }} + {0}",
            "f({{ a }}) + {0}",
            "-{{ a }} + {0}",
            "a + {{ b }} + {0}",
            "dbg! {{ {0} }}",
            "dbg! {{ a }}.max(1) + {0}",
            "dbg! {{ a }}? + {0}",
            "dbg!({{ a }}) + {0}",
            "dbg![a] + {0}",
            "a::f({{ b }}) + {0}",
            "!{{ a }} + {0}",
            "return !{{ a }} + {0}",
            "a != {{ b }} && {0}",
        ] {
            for (opening, closing) in ContinuedFixture::BODIES {
                assert_eq!(
                    OwnersFixture::with_owner(&format!("{opening} {body}{closing}")),
                    format!("{opening} {{{{ let owner; {body} }}}}{closing}")
                );
            }
        }
    }
}
