use super::leading_block::LeadingBlock;
use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::pattern_bars::PatternBars;
use super::template_point::TemplatePoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MatchArm {
    Subject,
    Pattern(PatternBars),
    Value(LeadingBlock),
    MacroMessage,
}

impl MatchArm {
    pub const START: Self = Self::Pattern(PatternBars::Ordinary);
    const COMMA: Lexeme<'static> = Lexeme::Symbol(',');

    pub fn before(self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>, end: TemplatePoint) -> Self {
        match self {
            Self::Value(leading_block) if lexeme != Self::COMMA => {
                Self::value_or_next_arm(leading_block.before(lexeme, trail, end))
            }
            _ => self,
        }
    }

    fn value_or_next_arm(leading_block: LeadingBlock) -> Self {
        match leading_block {
            LeadingBlock::ContinuedAt(_) => Self::START,
            _ => Self::Value(leading_block),
        }
    }

    pub fn after_a_comma(self) -> Self {
        match self {
            Self::Subject | Self::Value(_) => Self::START,
            Self::Pattern(_) | Self::MacroMessage => Self::MacroMessage,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::owners_fixture::OwnersFixture;

    #[test]
    fn a_guard_declares_its_owner_in_a_block() {
        for pattern in [
            "0",
            "0 | 1",
            "| 0",
            "| 0 | 1",
            "(0, _) | (_, 0)",
            "Some(0 | 1)",
            "0 | 1 => 2, 7",
            "7 => 2, 0 | 1",
            "7 => a | b, 0 | 1",
            "7 => {{ 2 }} 0 | 1",
            "7 => {{ 2 }}, 0 | 1",
            "7 => {{ 2 }} | 0 | 1",
            "7 => 'a: {{ 2 }} 0 | 1",
            "7 => if a {{ 2 }} else {{ 3 }} 0 | 1",
        ] {
            assert_eq!(
                OwnersFixture::with_owner(&format!(
                    "loop {{{{ match n {{{{ {pattern} if {{0}}=> 5, _ => 1 }}}} }}}}"
                )),
                format!(
                    "loop {{{{ match n {{{{ {pattern} if {{{{ let owner; {{0}} }}}}=> 5, _ => 1 }}}} }}}}"
                )
            );
        }
    }

    #[test]
    fn a_guard_ends_at_the_arrow_of_its_arm() {
        for condition in [
            "a == {0}",
            "a >= {0}",
            "a | b | {0}",
            "{0} == (|n| n > 1)(a)",
        ] {
            assert_eq!(
                OwnersFixture::with_owner(&format!(
                    "loop {{{{ match n {{{{ 7 if {condition}=> 5, _ => 1 }}}} }}}}"
                )),
                format!(
                    "loop {{{{ match n {{{{ 7 if {{{{ let owner; {condition} }}}}=> 5, _ => 1 }}}} }}}}"
                )
            );
        }
    }

    #[test]
    fn an_argument_in_the_value_of_an_arm_is_in_no_guard() {
        for arm in [
            "0 | 1 => {0}, _ if false",
            "7 => {{ a }}.or(b | c) == {0}, _ if false",
            "7 => {{ a }}? | {0}, _ if false",
            "7 => a | if b {{ {0} }} else {{ c }}, _ if false",
            "0 | 1 if a => {0}, _ if false",
            "7 => Row {{ a }} | b | if {0} {{ 1 }} else {{ 2 }}, _ if false",
            "7 => {{ a }}.b | if {0} {{ 1 }} else {{ 2 }}, _ if false",
            "7 => pick! {{ a }} | b | if {0} {{ 1 }} else {{ 2 }}, _ if false",
        ] {
            assert_eq!(
                OwnersFixture::with_owner(&format!(
                    "loop {{{{ match n {{{{ {arm} => 5, _ => 1 }}}} }}}}"
                )),
                format!("loop {{{{ let owner; match n {{{{ {arm} => 5, _ => 1 }}}} }}}}")
            );
        }
    }

    #[test]
    fn a_guard_of_a_pattern_macro_declares_its_owner_in_a_block() {
        for macro_name in ["matches!", "assert_matches!", "debug_assert_matches!"] {
            for end in [")", ",)", ", \"{{}}\", if a {{ 1 }} else {{ 2 }})"] {
                assert_eq!(
                    OwnersFixture::with_owner(&format!(
                        "loop {{{{ {macro_name}(n, 0 | 1 if a == {{0}}{end} }}}}"
                    )),
                    format!(
                        "loop {{{{ {macro_name}(n, 0 | 1 if {{{{ let owner; a == {{0}} }}}}{end} }}}}"
                    )
                );
            }
        }
    }

    #[test]
    fn a_branch_in_the_message_of_a_pattern_macro_is_no_guard() {
        for pattern in ["0 | 1 if a", "0 | 1"] {
            let text = |owner: &str| {
                format!(
                    "loop {{{{{owner} assert_matches!(n, {pattern}, \"\", 2, if {{0}} {{{{ 1 }}}} else {{{{ 2 }}}}) }}}}"
                )
            };
            assert_eq!(OwnersFixture::with_owner(&text("")), text(" let owner;"));
        }
    }

    #[test]
    fn an_async_block_in_a_guard_declares_the_owner() {
        assert_eq!(
            OwnersFixture::with_owner("loop {{ matches!(n, 0 | 1 if run(async {{ {0} }})) }}"),
            "loop {{ matches!(n, 0 | 1 if run(async {{ let owner; {0} }})) }}"
        );
    }
}
