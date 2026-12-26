use super::piece::Piece;
use super::template_code::TemplateCode;

pub struct DeferredPlaceholders;

impl DeferredPlaceholders {
    const STARTS_OF_A_CLOSURE_OR_A_LOOP_BODY: [char; 2] = ['|', '{'];

    pub fn of(pieces: &[Piece]) -> Vec<usize> {
        if pieces.iter().any(Self::may_defer) {
            Self::found_in(pieces)
        } else {
            Vec::new()
        }
    }

    fn may_defer(piece: &Piece) -> bool {
        matches!(piece, Piece::Literal(literal)
            if literal.contains(Self::STARTS_OF_A_CLOSURE_OR_A_LOOP_BODY))
    }

    fn found_in(pieces: &[Piece]) -> Vec<usize> {
        let mut deferred = TemplateCode::of_pieces(pieces).places().deferred;
        deferred.sort_unstable();
        deferred.dedup();
        deferred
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
}
