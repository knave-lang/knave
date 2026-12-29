use std::collections::BTreeMap;

use super::body_shape::BodyShape;
use super::piece::Piece;
use super::placeholder_body::PlaceholderBody;
use super::placeholder_scan::PlaceholderScan;
use super::template_edits::TemplateEdits;
use super::template_point::TemplatePoint;

pub struct TemplateOwners<'t> {
    pieces: &'t [Piece],
    edits: TemplateEdits<'t>,
}

impl<'t> TemplateOwners<'t> {
    const INNER_ATTRIBUTE_OPENING: &'static str = "#![";
    const INNER_ATTRIBUTE_CLOSING: &'static str = "]";
    const WHILE_LENGTH: usize = "while".len();

    pub fn new(pieces: &'t [Piece]) -> Self {
        Self {
            pieces,
            edits: TemplateEdits::new(pieces),
        }
    }

    pub fn declare(mut self, owners_by_argument: &[Vec<String>]) -> String {
        let mut declarations: BTreeMap<TemplatePoint, (BodyShape, String)> = BTreeMap::new();
        for (argument, PlaceholderBody { start, shape, .. }) in PlaceholderScan::of(self.pieces) {
            for owner in &owners_by_argument[argument] {
                let (_, declared) = declarations
                    .entry(start)
                    .or_insert_with(|| (shape, String::new()));
                declared.push_str(&format!(" let {owner};"));
            }
        }
        for (start, (shape, declared)) in declarations.into_iter().rev() {
            self.declare_in(start, shape, &declared);
        }
        self.edits.text()
    }

    fn declare_in(&mut self, start: TemplatePoint, shape: BodyShape, declared: &str) {
        match shape {
            BodyShape::Block { start } => self
                .edits
                .insert(self.after_inner_attributes(start), declared),
            BodyShape::Expression { end } => {
                self.edits.insert(start, &format!(" {{{declared}"));
                self.edits.insert(end, " }");
            }
            BodyShape::ContinuedBlock { end } => {
                self.edits.insert(start, &format!(" {{{declared} ("));
                self.edits.insert(end, ") }");
            }
            BodyShape::LetLoop { end } => {
                let opening = format!("loop {{{declared} if");
                self.edits
                    .replace_before(start, Self::WHILE_LENGTH, &opening);
                self.edits.insert(end, " else { break } }");
            }
            BodyShape::LetGuard => unreachable!("`OwnableUses` leaves a guard with a `let` out"),
        }
    }

    fn after_inner_attributes(&self, start: TemplatePoint) -> TemplatePoint {
        let Some(Piece::Literal(literal)) = self.pieces.get(start.piece) else {
            return start;
        };
        let block = &literal[start.offset..];
        let mut rest = block;
        while rest.trim_start().starts_with(Self::INNER_ATTRIBUTE_OPENING)
            && let Some(end) = rest.find(Self::INNER_ATTRIBUTE_CLOSING)
        {
            rest = &rest[end + Self::INNER_ATTRIBUTE_CLOSING.len()..];
        }
        TemplatePoint {
            offset: start.offset + block.len() - rest.len(),
            ..start
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::owners_fixture::OwnersFixture;

    #[test]
    fn a_template_without_owners_keeps_its_text() {
        let text = "{{ for x in {0} {{ {&1}.push({!name}, {T}); }} }}";
        assert_eq!(OwnersFixture::declared(text, &[&[], &[]]), text);
    }

    #[test]
    fn a_loop_body_declares_the_owner_first() {
        assert_eq!(
            OwnersFixture::with_owner(
                "{{ for _ in 0..3 {{ step(); total += {0}.len(); }} total }}"
            ),
            "{{ for _ in 0..3 {{ let owner; step(); total += {0}.len(); }} total }}"
        );
    }

    #[test]
    fn an_owner_goes_after_the_inner_attributes_of_a_block() {
        assert_eq!(
            OwnersFixture::with_owner("loop {{ #![allow(a)] #![allow(b)] f({0}); }}"),
            "loop {{ #![allow(a)] #![allow(b)] let owner; f({0}); }}"
        );
    }

    #[test]
    fn the_innermost_body_declares_the_owner() {
        assert_eq!(
            OwnersFixture::with_owner("loop {{ call(|| {{ {0} }}); }}"),
            "loop {{ call(|| {{ let owner; {0} }}); }}"
        );
    }

    #[test]
    fn a_closure_without_braces_gets_a_block() {
        assert_eq!(
            OwnersFixture::with_owner("some.map_or(0, |n| n + {0}.len())"),
            "some.map_or(0, |n| {{ let owner; n + {0}.len() }})"
        );
    }

    #[test]
    fn a_closure_that_ends_the_template_gets_a_block() {
        assert_eq!(
            OwnersFixture::with_owner("|n| n + {0}"),
            "|n| {{ let owner; n + {0} }}"
        );
    }

    #[test]
    fn a_closure_that_a_comma_ends_gets_a_block() {
        assert_eq!(
            OwnersFixture::with_owner("some.map_or_else(|| {0}.len(), str::len)"),
            "some.map_or_else(|| {{ let owner; {0}.len() }}, str::len)"
        );
    }

    #[test]
    fn a_closure_that_a_closure_returns_gets_its_own_block() {
        assert_eq!(
            OwnersFixture::with_owner("keep(|x| |y| x + y + {0})"),
            "keep(|x| |y| {{ let owner; x + y + {0} }})"
        );
    }

    #[test]
    fn a_closure_that_starts_with_a_minus_gets_a_block() {
        assert_eq!(
            OwnersFixture::with_owner("some.map(|n| -n + {0})"),
            "some.map(|n| {{ let owner; -n + {0} }})"
        );
    }

    #[test]
    fn a_closure_with_a_result_type_declares_the_owner_in_its_block() {
        assert_eq!(
            OwnersFixture::with_owner("some.map(|n| -> usize {{ n + {0} }})"),
            "some.map(|n| -> usize {{ let owner; n + {0} }})"
        );
    }

    #[test]
    fn a_while_condition_gets_a_block() {
        assert_eq!(
            OwnersFixture::with_owner("while total < {0}.len() {{ total += 1; }}"),
            "while {{ let owner; total < {0}.len()  }}{{ total += 1; }}"
        );
    }

    #[test]
    fn a_while_body_declares_the_owner_apart_from_its_condition() {
        assert_eq!(
            OwnersFixture::with_owner("while total < 3 {{ total += {0}; }}"),
            "while total < 3 {{ let owner; total += {0}; }}"
        );
    }

    #[test]
    fn a_closure_in_a_let_chain_keeps_its_owner() {
        assert_eq!(
            OwnersFixture::with_owner("while call(|| {0}) && let Some(x) = next() {{ use(x); }}"),
            "while call(|| {{ let owner; {0} }}) && let Some(x) = next() {{ use(x); }}"
        );
    }

    #[test]
    fn a_comma_between_the_generics_of_a_cast_keeps_a_closure_open() {
        assert_eq!(
            OwnersFixture::with_owner("map(|n| n as Pair<u8, u8> == {0}, 1)"),
            "map(|n| {{ let owner; n as Pair<u8, u8> == {0} }}, 1)"
        );
    }

    #[test]
    fn a_comma_after_an_arrow_between_generics_keeps_a_closure_open() {
        assert_eq!(
            OwnersFixture::with_owner("map(|_| f::<fn(u8) -> u8, u8>({0}), 1)"),
            "map(|_| {{ let owner; f::<fn(u8) -> u8, u8>({0}) }}, 1)"
        );
    }

    #[test]
    fn an_outer_attribute_keeps_a_body_open() {
        assert_eq!(
            OwnersFixture::with_owner("loop {{ #[allow(a)] let x = {0}; }}"),
            "loop {{ let owner; #[allow(a)] let x = {0}; }}"
        );
    }

    #[test]
    fn a_struct_after_a_guard_keeps_a_closure_open() {
        assert_eq!(
            OwnersFixture::with_owner("match n {{ k if k > 1 => || Row {{ step: {0} }}, _ => f }}"),
            "match n {{ k if k > 1 => || {{ let owner; Row {{ step: {0} }} }}, _ => f }}"
        );
    }

    #[test]
    fn a_comma_between_the_parameters_of_an_inner_closure_keeps_the_outer_open() {
        assert_eq!(
            OwnersFixture::with_owner("keep(|x| {0}.run = |y, z| y)"),
            "keep(|x| {{ let owner; {0}.run = |y, z| y }})"
        );
    }

    #[test]
    fn a_block_in_a_closure_of_a_loop_head_keeps_the_closure_open() {
        assert_eq!(
            OwnersFixture::with_owner("while let f = |n| n + {{ 1 }} + {0} {{ g(); }}"),
            "while let f = |n| {{ let owner; n + {{ 1 }} + {0}  }}{{ g(); }}"
        );
    }

    #[test]
    fn a_comma_after_a_comparison_beside_a_cast_ends_a_closure() {
        for operator in ["+", "*", "&"] {
            assert_eq!(
                OwnersFixture::with_owner(&format!(
                    "map(|n| n as usize {operator} width < {{0}}.len(), 1)"
                )),
                format!(
                    "map(|n| {{{{ let owner; n as usize {operator} width < {{0}}.len() }}}}, 1)"
                )
            );
        }
    }

    #[test]
    fn a_comma_after_a_comparison_with_a_name_ends_a_closure() {
        assert_eq!(
            OwnersFixture::with_owner("map(|_| {!name} < {0}.len(), 1)"),
            "map(|_| {{ let owner; {!name} < {0}.len() }}, 1)"
        );
    }

    #[test]
    fn a_struct_that_a_type_placeholder_names_is_no_closure_body() {
        assert_eq!(
            OwnersFixture::with_owner("map(|| {T} {{ size: {0} }})"),
            "map(|| {{ let owner; {T} {{ size: {0} }} }})"
        );
    }

    #[test]
    fn a_straight_line_template_gets_a_block() {
        assert_eq!(
            OwnersFixture::with_owner("{0}.len() + 1"),
            " {{ let owner;{0}.len() + 1 }}"
        );
    }

    #[test]
    fn a_comma_between_generic_arguments_keeps_a_closure_open() {
        assert_eq!(
            OwnersFixture::with_owner("map(|_| {0}.collect::<Map<_, fn(u8) -> u8>>().len(), 1)"),
            "map(|_| {{ let owner; {0}.collect::<Map<_, fn(u8) -> u8>>().len() }}, 1)"
        );
    }

    #[test]
    fn a_comma_of_a_qualified_path_keeps_a_closure_open() {
        assert_eq!(
            OwnersFixture::with_owner("map(|_| <Map<u8, u8> as Size>::of({0}), 1)"),
            "map(|_| {{ let owner; <Map<u8, u8> as Size>::of({0}) }}, 1)"
        );
    }

    #[test]
    fn a_comma_after_a_comparison_ends_a_closure() {
        assert_eq!(
            OwnersFixture::with_owner("map(|n| n < {0}.len(), 1)"),
            "map(|n| {{ let owner; n < {0}.len() }}, 1)"
        );
    }

    #[test]
    fn a_comma_between_the_parameters_of_a_returned_closure_ends_nothing() {
        assert_eq!(
            OwnersFixture::with_owner("keep(|x| |y, z| x + {0})"),
            "keep(|x| |y, z| {{ let owner; x + {0} }})"
        );
    }

    #[test]
    fn a_borrowed_closure_gets_a_block() {
        assert_eq!(
            OwnersFixture::with_owner("filter(&|n: &u8| n == {0})"),
            "filter(&|n: &u8| {{ let owner; n == {0} }})"
        );
    }

    #[test]
    fn a_while_condition_ends_after_its_match() {
        assert_eq!(
            OwnersFixture::with_owner("while match {0} {{ 0 => false, n => t < n }} {{ t += 1; }}"),
            "while {{ let owner; match {0} {{ 0 => false, n => t < n }}  }}{{ t += 1; }}"
        );
    }

    #[test]
    fn a_while_condition_ends_after_its_if() {
        assert_eq!(
            OwnersFixture::with_owner("while if {0} {{ a }} else {{ b }} {{ t += 1; }}"),
            "while {{ let owner; if {0} {{ a }} else {{ b }}  }}{{ t += 1; }}"
        );
    }

    #[test]
    fn a_while_condition_ends_after_its_own_block() {
        assert_eq!(
            OwnersFixture::with_owner("while {{ step(); {0} }} {{ t += 1; }}"),
            "while {{ let owner; {{ step(); {0} }}  }}{{ t += 1; }}"
        );
    }

    #[test]
    fn a_struct_pattern_of_a_for_loop_is_no_body() {
        assert_eq!(
            OwnersFixture::with_owner("for Range {{ start, end }} in ranges {{ t += {0}; }}"),
            "for Range {{ start, end }} in ranges {{ let owner; t += {0}; }}"
        );
    }

    #[test]
    fn a_struct_pattern_of_a_while_let_loop_is_no_body() {
        assert_eq!(
            OwnersFixture::with_owner(
                "loop {{ while let Range {{ start, end }} = next() {{ t += {0}; }} }}"
            ),
            "loop {{ while let Range {{ start, end }} = next() {{ let owner; t += {0}; }} }}"
        );
    }

    #[test]
    fn a_lifetime_binder_is_no_loop() {
        assert_eq!(
            OwnersFixture::with_owner("call::<dyn for<'a> Fn(&'a u8)>(); {{ t += {0}; }}"),
            " {{ let owner;call::<dyn for<'a> Fn(&'a u8)>(); {{ t += {0}; }} }}"
        );
    }

    #[test]
    fn two_arguments_of_one_closure_share_its_block() {
        assert_eq!(
            OwnersFixture::declared("some.map(|_| {0} + {1})", &[&["first"], &["second"]]),
            "some.map(|_| {{ let first; let second; {0} + {1} }})"
        );
    }

    #[test]
    fn bodies_that_end_together_each_get_a_block() {
        assert_eq!(
            OwnersFixture::declared("{0}.run = || {1}", &[&["first"], &["second"]]),
            " {{ let first;{0}.run = || {{ let second; {1} }} }}"
        );
    }

    #[test]
    fn an_owner_goes_after_a_brace_in_a_string() {
        assert_eq!(
            OwnersFixture::with_owner("loop {{ log(\"{{\"); f({0}); }}"),
            "loop {{ let owner; log(\"{{\"); f({0}); }}"
        );
    }

    #[test]
    fn values_outside_a_pattern_macro_have_no_guard() {
        for opening in ["call!", "matches ="] {
            assert_eq!(
                OwnersFixture::with_owner(&format!(
                    "loop {{{{ {opening} (n, a | if {{0}} {{{{ 1 }}}} else {{{{ 2 }}}}); }}}}"
                )),
                format!(
                    "loop {{{{ let owner; {opening} (n, a | if {{0}} {{{{ 1 }}}} else {{{{ 2 }}}}); }}}}"
                )
            );
        }
    }

    #[test]
    fn an_async_block_declares_the_owner() {
        for block in ["async", "async move"] {
            assert_eq!(
                OwnersFixture::with_owner(&format!(
                    "loop {{{{ keep({block} {{{{ {{0}} }}}}); }}}}"
                )),
                format!("loop {{{{ keep({block} {{{{ let owner; {{0}} }}}}); }}}}")
            );
        }
    }

    #[test]
    fn an_async_closure_gets_a_block() {
        assert_eq!(
            OwnersFixture::with_owner("loop {{ keep(async || {0}); }}"),
            "loop {{ keep(async || {{ let owner; {0} }}); }}"
        );
    }

    #[test]
    fn an_owner_of_a_while_let_condition_belongs_to_the_pass() {
        assert_eq!(
            OwnersFixture::with_owner(
                "'a: while let Some(x) = next({0}) {{ use(x); }} {{ last() }}"
            ),
            "'a: loop {{ let owner; if let Some(x) = next({0}) {{ use(x); }} else {{ break }} }} {{ last() }}"
        );
    }

    #[test]
    fn the_owners_around_the_let_of_a_chain_belong_to_the_pass() {
        assert_eq!(
            OwnersFixture::declared(
                "while {0} && let Some(x) = next({1}) && let Some(y) = f({2}) {{ use({3}); }}",
                &[&["first"], &["second"], &["third"], &["fourth"]]
            ),
            "loop {{ let first; let second; let third; \
             if {0} && let Some(x) = next({1}) && let Some(y) = f({2}) \
             {{ let fourth; use({3}); }} else {{ break }} }}"
        );
    }

    #[test]
    fn an_owner_in_the_body_of_a_while_let_loop_keeps_the_loop() {
        assert_eq!(
            OwnersFixture::with_owner("while let Some(x) = next() {{ use({0}); }}"),
            "while let Some(x) = next() {{ let owner; use({0}); }}"
        );
    }

    #[test]
    fn a_let_chain_in_a_while_condition_keeps_its_owner() {
        assert_eq!(
            OwnersFixture::with_owner(
                "while f(while {0} && let Some(x) = next() {{ }}) {{ g(); }}"
            ),
            "while f(loop {{ let owner; if {0} && let Some(x) = next() {{ }} else {{ break }} }}) {{ g(); }}"
        );
    }

    #[test]
    fn a_let_loop_that_ends_a_closure_ends_inside_the_block_of_the_closure() {
        assert_eq!(
            OwnersFixture::declared(
                "keep(|| {0} + while let Some(x) = next({1}) {{ }}, 1)",
                &[&["first"], &["second"]]
            ),
            "keep(|| {{ let first; {0} + loop {{ let second; if let Some(x) = next({1}) {{ }} \
             else {{ break }} }} }}, 1)"
        );
    }

    #[test]
    fn an_owner_of_a_closure_whose_body_is_one_block_goes_in_that_block() {
        for end in ["", ")", ", 1)", "; 1)"] {
            assert_eq!(
                OwnersFixture::with_owner(&format!("keep(|n| {{{{ n + {{0}} }}}}{end}")),
                format!("keep(|n| {{{{ let owner; n + {{0}} }}}}{end}")
            );
        }
    }

    #[test]
    fn a_closure_ends_after_the_block_of_its_result_type() {
        assert_eq!(
            OwnersFixture::declared(
                "loop {{ f = |n| -> u8 {{ {0} }} + {1}; }}",
                &[&["first"], &["second"]]
            ),
            "loop {{ let second; f = |n| -> u8 {{ let first; {0} }} + {1}; }}"
        );
    }
}
