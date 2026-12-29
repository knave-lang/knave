use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::template_point::TemplatePoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LeadingBlock {
    ArmStart,
    StatementStart,
    MacroPath,
    MacroMark,
    Absent,
    Open,
    FollowedByADot(TemplatePoint),
    ContinuedAt(TemplatePoint),
}

impl LeadingBlock {
    const BLOCK_END: Lexeme<'static> = Lexeme::Symbol('}');
    const DOT: Lexeme<'static> = Lexeme::Symbol('.');
    const TRY: Lexeme<'static> = Lexeme::Symbol('?');
    const ELSE: Lexeme<'static> = Lexeme::Word("else");
    const MACRO_MARK: Lexeme<'static> = Lexeme::Symbol('!');
    const BLOCK_START: Lexeme<'static> = Lexeme::Symbol('{');
    const PATH_MARKS: [Lexeme<'static>; 2] = [Lexeme::Symbol(':'), Lexeme::Symbol('#')];

    pub fn before(self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>, end: TemplatePoint) -> Self {
        match self {
            Self::ArmStart | Self::StatementStart if lexeme.starts_a_block_expression() => {
                Self::Open
            }
            Self::StatementStart | Self::MacroPath | Self::MacroMark => {
                self.in_a_macro_call(lexeme)
            }
            Self::Open if trail.follows(Self::BLOCK_END) => Self::after_the_block(lexeme, end),
            Self::FollowedByADot(dot) if lexeme == Self::DOT => Self::ContinuedAt(dot),
            Self::ArmStart | Self::FollowedByADot(_) => Self::Absent,
            Self::Absent | Self::Open | Self::ContinuedAt(_) => self,
        }
    }

    fn in_a_macro_call(self, lexeme: Lexeme<'_>) -> Self {
        match self {
            Self::MacroPath if lexeme == Self::MACRO_MARK => Self::MacroMark,
            Self::MacroMark if lexeme == Self::BLOCK_START => Self::Open,
            Self::MacroMark => Self::Absent,
            _ => Self::along_a_macro_path(lexeme),
        }
    }

    fn along_a_macro_path(lexeme: Lexeme<'_>) -> Self {
        match lexeme {
            Lexeme::Word(_) if lexeme.ends_operand() => Self::MacroPath,
            _ if Self::PATH_MARKS.contains(&lexeme) => Self::MacroPath,
            _ => Self::Absent,
        }
    }

    fn after_the_block(lexeme: Lexeme<'_>, end: TemplatePoint) -> Self {
        match lexeme {
            Self::ELSE => Self::Open,
            Self::DOT => Self::FollowedByADot(end),
            Self::TRY => Self::Absent,
            _ => Self::ContinuedAt(end),
        }
    }

    pub fn is_continued_before(self, end: TemplatePoint) -> bool {
        matches!(self, Self::ContinuedAt(continuation) if continuation <= end)
    }

    pub fn is_whole_before(self, end: TemplatePoint) -> bool {
        match self {
            Self::Open => true,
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
