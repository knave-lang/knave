use super::piece::Piece;
use super::placeholder_scan::PlaceholderScan;

pub struct DeferredPlaceholders;

impl DeferredPlaceholders {
    const CLOSURE_BAR: char = '|';
    const LOOPS: [&'static str; 3] = ["loop", "while", "for"];

    pub fn of(pieces: &[Piece]) -> Vec<usize> {
        if !pieces.iter().any(Self::writes_a_deferral) {
            return Vec::new();
        }
        let mut deferred: Vec<usize> = PlaceholderScan::of(pieces)
            .into_iter()
            .filter(|(_, body)| body.is_deferred)
            .map(|(index, _)| index)
            .collect();
        deferred.sort_unstable();
        deferred.dedup();
        deferred
    }

    fn writes_a_deferral(piece: &Piece) -> bool {
        let Piece::Literal(literal) = piece else {
            return false;
        };
        literal.contains(Self::CLOSURE_BAR)
            || Self::LOOPS.iter().any(|keyword| literal.contains(keyword))
    }
}

#[cfg(test)]
mod tests {
    use super::DeferredPlaceholders;
    use crate::core::ParsedTemplate;

    struct DeferralFixture;

    impl DeferralFixture {
        fn deferred(text: &str) -> Vec<usize> {
            let parsed = ParsedTemplate::parse(text).expect("a template");
            DeferredPlaceholders::of(parsed.pieces())
        }
    }

    #[test]
    fn a_straight_line_template_runs_each_argument_once() {
        assert!(DeferralFixture::deferred("{0}.len() + {1}.len()").is_empty());
    }

    #[test]
    fn an_argument_in_a_closure_without_braces_is_deferred() {
        assert_eq!(DeferralFixture::deferred("{0}.unwrap_or_else(|| {1})"), [1]);
    }

    #[test]
    fn an_argument_in_a_closure_block_is_deferred() {
        assert_eq!(
            DeferralFixture::deferred("{0}.map(|item| {{ item.len() + {1} }})"),
            [1]
        );
    }

    #[test]
    fn a_comma_ends_a_closure_without_braces() {
        assert!(DeferralFixture::deferred("pair(|| 1, {0})").is_empty());
    }

    #[test]
    fn a_closure_that_takes_two_parameters_defers_its_body() {
        assert_eq!(
            DeferralFixture::deferred("{0}.fold(0, |total, (key, _)| total + key + {1})"),
            [1]
        );
    }

    #[test]
    fn a_closure_without_braces_runs_past_an_inner_block() {
        assert_eq!(
            DeferralFixture::deferred("{0}.map(|x| if x {{ {1} }} else {{ {2} }})"),
            [1, 2]
        );
    }

    #[test]
    fn a_closure_in_a_struct_field_defers_its_body() {
        assert_eq!(DeferralFixture::deferred("Holder {{ run: || {0} }}"), [0]);
    }

    #[test]
    fn a_closure_in_a_match_arm_defers_its_body() {
        assert_eq!(
            DeferralFixture::deferred("match {0} {{ _ => || {1} }}"),
            [1]
        );
    }

    #[test]
    fn a_closure_that_a_closure_returns_defers_its_body() {
        assert_eq!(DeferralFixture::deferred("keep(|x| |y| x + y + {0})"), [0]);
    }

    #[test]
    fn a_logical_or_is_no_closure() {
        assert!(DeferralFixture::deferred("{0} || {1}").is_empty());
    }

    #[test]
    fn a_moved_closure_defers_its_body() {
        assert_eq!(DeferralFixture::deferred("spawn(move || {0})"), [0]);
    }

    #[test]
    fn a_loop_body_is_deferred() {
        assert_eq!(
            DeferralFixture::deferred(
                "{{ let mut last = {0}; loop {{ last = {1}; break; }} last }}"
            ),
            [1]
        );
    }

    #[test]
    fn a_for_loop_runs_its_iterator_once_and_its_body_repeatedly() {
        assert_eq!(
            DeferralFixture::deferred("{{ for item in {0} {{ total += {1}; }} total }}"),
            [1]
        );
    }

    #[test]
    fn a_while_loop_repeats_its_condition() {
        assert_eq!(
            DeferralFixture::deferred("{{ while {0} {{ step(); }} {1} }}"),
            [0]
        );
    }

    #[test]
    fn a_while_loop_repeats_each_argument_beside_a_let() {
        assert_eq!(
            DeferralFixture::deferred("while {0} && let Some(x) = next({1}) {{ use(x); }}"),
            [0, 1]
        );
    }

    #[test]
    fn a_block_after_a_word_that_starts_no_loop_runs_once() {
        assert!(DeferralFixture::deferred("if {0} {{ {1} }} else {{ {2} }}").is_empty());
    }

    #[test]
    fn an_argument_after_a_loop_runs_once() {
        assert!(DeferralFixture::deferred("{{ loop {{ break; }} {0} }}").is_empty());
    }

    #[test]
    fn a_bar_inside_a_string_is_no_closure() {
        assert!(DeferralFixture::deferred("format!(\"|{{}}|\", {0})").is_empty());
    }

    #[test]
    fn a_guard_after_alternatives_outside_a_body_is_not_deferred() {
        assert!(DeferralFixture::deferred("match {0} {{ 0 | 1 if {1} => 2, _ => 3 }}").is_empty());
    }

    #[test]
    fn a_guard_after_alternatives_that_start_with_a_bar_is_deferred() {
        assert_eq!(
            DeferralFixture::deferred("match {0} {{ | 0 | 1 if {1} => 2, _ => 3 }}"),
            [1]
        );
    }

    #[test]
    fn a_guard_after_one_pattern_that_starts_with_a_bar_is_not_deferred() {
        assert!(DeferralFixture::deferred("match {0} {{ | 0 if {1} => 2, _ => 3 }}").is_empty());
    }

    #[test]
    fn an_async_block_defers_only_with_a_body_around_it() {
        assert_eq!(
            DeferralFixture::deferred("{{ async {{ {0} }}; loop {{ async {{ {1} }}; }} }}"),
            [1]
        );
    }

    #[test]
    fn an_async_closure_defers_its_body() {
        assert_eq!(DeferralFixture::deferred("keep(async || {0})"), [0]);
    }

    #[test]
    fn a_guard_with_a_let_is_deferred_as_the_same_guard_without_one() {
        for (pattern, deferred) in [("| 0 | 1", vec![0]), ("0 | 1", Vec::new())] {
            let text =
                format!("match 1 {{{{ {pattern} if let Some(x) = f({{0}}) => x, _ => 1 }}}}");
            assert_eq!(DeferralFixture::deferred(&text), deferred, "{text}");
        }
    }

    #[test]
    fn a_bar_in_brackets_after_the_leading_bar_defers_no_guard() {
        for pattern in [
            "| Some(0 | 1)",
            "| Some(| 0)",
            "| Some(0 | 1) | None",
            "| Row {{ step: 0 | 1 }} | None",
            "| Some(| 0) | None",
        ] {
            let text = format!("match 1 {{{{ {pattern} if {{0}} => 2, _ => 3 }}}}");
            assert!(DeferralFixture::deferred(&text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_bar_in_brackets_after_an_alternative_keeps_the_guard_deferred() {
        assert_eq!(
            DeferralFixture::deferred("match 1 {{ | None | Some(0 | 1) if {0} => 2, _ => 3 }}"),
            [0]
        );
    }
}
