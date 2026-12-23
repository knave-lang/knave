use std::collections::BTreeMap;
use std::path::Path;

use syn::visit::{self, Visit};
use syn::{Expr, ExprLit, Ident, ImplItemConst, ItemConst, Lit};

use crate::failure::TaskFailure;
use crate::loosened_limit::LoosenedLimit;
use crate::test_code::TestCode;

#[derive(Clone, Copy)]
enum Bound {
    Maximum,
    Minimum,
}

impl Bound {
    const MAXIMUM_PREFIX: &str = "MAXIMUM_";
    const MINIMUM_PREFIX: &str = "MINIMUM_";

    fn named_by(constant: &str) -> Option<Self> {
        if constant.starts_with(Self::MAXIMUM_PREFIX) {
            Some(Self::Maximum)
        } else if constant.starts_with(Self::MINIMUM_PREFIX) {
            Some(Self::Minimum)
        } else {
            None
        }
    }
}

struct LimitConstant {
    bound: Bound,
    value: f64,
}

impl LimitConstant {
    fn is_loosened_to(&self, head: f64) -> bool {
        match self.bound {
            Bound::Maximum => head > self.value,
            Bound::Minimum => head < self.value,
        }
    }
}

pub struct LimitConstants {
    limits: BTreeMap<String, LimitConstant>,
}

impl LimitConstants {
    pub fn parse(file: &str, text: &str) -> Result<Self, TaskFailure> {
        let mut syntax = syn::parse_file(text)
            .map_err(|error| TaskFailure::unparsable(Path::new(file), &error))?;
        TestCode::strip(&mut syntax);
        let mut limits = BTreeMap::new();
        for (name, value) in ConstantCollector::constants(&syntax) {
            let Some(bound) = Bound::named_by(&name) else {
                continue;
            };
            let value = Self::limit(file, &name, value)?;
            if limits
                .insert(name.clone(), LimitConstant { bound, value })
                .is_some()
            {
                return Err(TaskFailure::new(format!(
                    "`{file}` defines the limit `{name}` twice"
                )));
            }
        }
        Ok(Self { limits })
    }

    pub fn count(&self) -> usize {
        self.limits.len()
    }

    pub fn loosened_in(&self, head: &Self) -> Vec<LoosenedLimit> {
        self.limits
            .iter()
            .filter_map(|(name, limit)| match head.value_of(name) {
                Some(value) => limit
                    .is_loosened_to(value)
                    .then(|| LoosenedLimit::changed(name, limit.value, value)),
                None => Some(LoosenedLimit::removed(name, limit.value)),
            })
            .collect()
    }

    fn value_of(&self, name: &str) -> Option<f64> {
        self.limits.get(name).map(|limit| limit.value)
    }

    fn limit(file: &str, name: &str, value: &Expr) -> Result<f64, TaskFailure> {
        Self::number(value).ok_or_else(|| {
            TaskFailure::new(format!(
                "`{file}` does not write the limit `{name}` as a literal number"
            ))
        })
    }

    fn number(value: &Expr) -> Option<f64> {
        match value {
            Expr::Lit(ExprLit {
                lit: Lit::Int(integer),
                ..
            }) => integer.base10_parse().ok(),
            Expr::Lit(ExprLit {
                lit: Lit::Float(float),
                ..
            }) => float.base10_parse().ok(),
            _ => None,
        }
    }
}

#[derive(Default)]
struct ConstantCollector<'ast> {
    found: Vec<(String, &'ast Expr)>,
}

impl<'ast> ConstantCollector<'ast> {
    fn constants(syntax: &'ast syn::File) -> Vec<(String, &'ast Expr)> {
        let mut collector = Self::default();
        collector.visit_file(syntax);
        collector.found
    }

    fn collect(&mut self, name: &Ident, value: &'ast Expr) {
        self.found.push((name.to_string(), value));
    }
}

impl<'ast> Visit<'ast> for ConstantCollector<'ast> {
    fn visit_item_const(&mut self, constant: &'ast ItemConst) {
        self.collect(&constant.ident, &constant.expr);
        visit::visit_item_const(self, constant);
    }

    fn visit_impl_item_const(&mut self, constant: &'ast ImplItemConst) {
        self.collect(&constant.ident, &constant.expr);
        visit::visit_impl_item_const(self, constant);
    }
}

#[cfg(test)]
mod tests {
    use super::LimitConstants;
    use crate::loosened_limit::LoosenedLimit;

    struct LimitCase;

    impl LimitCase {
        const FILE: &str = "xtask/src/gate.rs";

        fn limits(constants: &str) -> LimitConstants {
            LimitConstants::parse(
                Self::FILE,
                &format!("struct Gate; impl Gate {{ {constants} }}"),
            )
            .expect("the limits read")
        }

        fn loosened(base: &str, head: &str) -> Vec<LoosenedLimit> {
            Self::limits(base).loosened_in(&Self::limits(head))
        }
    }

    #[test]
    fn a_raised_maximum_is_loosened() {
        assert_eq!(
            LimitCase::loosened(
                "const MAXIMUM_METHODS: usize = 7;",
                "const MAXIMUM_METHODS: usize = 8;"
            ),
            [LoosenedLimit::changed("MAXIMUM_METHODS", 7.0, 8.0)]
        );
    }

    #[test]
    fn a_lowered_minimum_is_loosened() {
        assert_eq!(
            LimitCase::loosened(
                "const MINIMUM_COVERAGE: f64 = 99.0;",
                "const MINIMUM_COVERAGE: f64 = 98.5;"
            ),
            [LoosenedLimit::changed("MINIMUM_COVERAGE", 99.0, 98.5)]
        );
    }

    #[test]
    fn a_removed_limit_is_loosened() {
        assert_eq!(
            LimitCase::loosened("const MAXIMUM_METHODS: usize = 7;", ""),
            [LoosenedLimit::removed("MAXIMUM_METHODS", 7.0)]
        );
    }

    #[test]
    fn a_tightened_an_unchanged_and_a_new_limit_are_not_loosened() {
        let base = "const MAXIMUM_METHODS: usize = 7; const MINIMUM_COVERAGE: f64 = 98.5; const MAXIMUM_CRAP: f64 = 8.0;";
        let head = "const MAXIMUM_METHODS: usize = 6; const MINIMUM_COVERAGE: f64 = 99.0; const MAXIMUM_CRAP: f64 = 8.0; const MAXIMUM_FIELDS: usize = 10;";
        assert_eq!(LimitCase::loosened(base, head), []);
    }

    #[test]
    fn a_limit_outside_an_impl_counts() {
        let limits = LimitConstants::parse(LimitCase::FILE, "const MAXIMUM_CRAP: f64 = 8.0;")
            .expect("the limits read");
        assert_eq!(limits.count(), 1);
    }

    #[test]
    fn other_constants_and_test_code_hold_no_limit() {
        let text = "const README: &str = \"README.md\"; #[cfg(test)] mod tests { const MAXIMUM_CRAP: f64 = 8.0; }";
        let limits = LimitConstants::parse(LimitCase::FILE, text).expect("the limits read");
        assert_eq!(limits.count(), 0);
    }

    #[test]
    fn a_limit_that_is_not_a_literal_number_fails() {
        let failure = LimitConstants::parse(LimitCase::FILE, "const MAXIMUM_CRAP: f64 = OTHER;")
            .err()
            .expect("the limit is no number");
        assert_eq!(
            failure.to_string(),
            "`xtask/src/gate.rs` does not write the limit `MAXIMUM_CRAP` as a literal number"
        );
    }

    #[test]
    fn a_limit_defined_twice_fails() {
        let text = "struct Gate; struct Other; impl Gate { const MAXIMUM_CRAP: f64 = 9.0; } impl Other { const MAXIMUM_CRAP: f64 = 8.0; }";
        let failure = LimitConstants::parse(LimitCase::FILE, text)
            .err()
            .expect("the limit is ambiguous");
        assert_eq!(
            failure.to_string(),
            "`xtask/src/gate.rs` defines the limit `MAXIMUM_CRAP` twice"
        );
    }

    #[test]
    fn unparsable_limits_name_their_file() {
        let failure = LimitConstants::parse(LimitCase::FILE, "impl {")
            .err()
            .expect("the source is unparsable");
        assert!(
            failure
                .to_string()
                .starts_with("cannot parse `xtask/src/gate.rs`"),
            "{failure}"
        );
    }
}
