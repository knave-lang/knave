use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use syn::visit::{self, Visit};
use syn::{Expr, ExprLit, Ident, ImplItemConst, ItemConst, Lit, TraitItemConst, Type};

use crate::failure::TaskFailure;
use crate::functions::SourceTree;
use crate::loosened_limit::LoosenedLimit;
use crate::parsed_source::ParsedSource;
use crate::repeated_limit::RepeatedLimit;

#[derive(Default)]
pub struct LimitConstants {
    limits: BTreeMap<String, LimitConstant>,
}

impl LimitConstants {
    pub const DIRECTORY: &str = "xtask/src";

    pub fn read(root: &Path) -> Result<Self, TaskFailure> {
        let directories = BTreeSet::from([root.join(Self::DIRECTORY)]);
        let files = SourceTree::new(root, directories).files()?;
        let crate_directories = [Self::DIRECTORY.to_string()];
        Self::of(&ParsedSource::all_production(files, &crate_directories))
    }

    fn of(sources: &[ParsedSource]) -> Result<Self, TaskFailure> {
        let mut limits = Self::default();
        for source in sources {
            limits.add_each_of(source)?;
        }
        Ok(limits)
    }

    fn add_each_of(&mut self, source: &ParsedSource) -> Result<(), TaskFailure> {
        for constant in ConstantCollector::constants(source.syntax()) {
            if let Some(bound) = Bound::named_by(&constant.name)
                && let Some(value) = constant.number_in(source.file())?
            {
                self.limits
                    .entry(constant.name)
                    .or_insert_with(|| LimitConstant::new(bound))
                    .values
                    .push(value);
            }
        }
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.limits.len()
    }

    pub fn loosened_in(&self, head: &Self) -> Vec<LoosenedLimit> {
        self.limits
            .iter()
            .filter_map(|(name, limit)| limit.loosened_in(name, head.values_of(name)))
            .collect()
    }

    pub fn repeated(&self) -> Vec<RepeatedLimit> {
        self.limits
            .iter()
            .filter(|(_, limit)| limit.is_repeated())
            .map(|(name, limit)| RepeatedLimit::new(name, &limit.values))
            .collect()
    }

    fn values_of(&self, name: &str) -> &[f64] {
        self.limits
            .get(name)
            .map_or(&[], |limit| limit.values.as_slice())
    }
}

struct LimitConstant {
    bound: Bound,
    values: Vec<f64>,
}

impl LimitConstant {
    fn new(bound: Bound) -> Self {
        Self {
            bound,
            values: Vec::new(),
        }
    }

    fn loosened_in(&self, name: &str, head: &[f64]) -> Option<LoosenedLimit> {
        let base = self.bound.strictest(&self.values);
        match head {
            [] => Some(LoosenedLimit::removed(name, base)),
            [value] => self
                .is_loosened(base, *value)
                .then(|| LoosenedLimit::changed(name, base, *value)),
            _ => None,
        }
    }

    fn is_repeated(&self) -> bool {
        self.values.len() > 1
    }

    fn is_loosened(&self, base: f64, head: f64) -> bool {
        match self.bound {
            Bound::Maximum => head > base,
            Bound::Minimum => head < base,
        }
    }
}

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

    fn strictest(self, values: &[f64]) -> f64 {
        let values = values.iter().copied();
        match self {
            Self::Maximum => values.fold(f64::INFINITY, f64::min),
            Self::Minimum => values.fold(f64::NEG_INFINITY, f64::max),
        }
    }
}

struct NamedConstant<'ast> {
    name: String,
    declared_type: &'ast Type,
    value: &'ast Expr,
}

impl NamedConstant<'_> {
    const NUMERIC_TYPES: [&'static str; 14] = [
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
        "f32", "f64",
    ];

    fn number_in(&self, file: &str) -> Result<Option<f64>, TaskFailure> {
        let number = self.literal_number();
        if number.is_none() && self.is_numeric() {
            return Err(TaskFailure::new(format!(
                "`{file}` does not write the limit `{}` as a literal number",
                self.name
            )));
        }
        Ok(number)
    }

    fn is_numeric(&self) -> bool {
        match self.declared_type {
            Type::Path(declared) => Self::NUMERIC_TYPES
                .iter()
                .any(|numeric| declared.path.is_ident(numeric)),
            _ => false,
        }
    }

    fn literal_number(&self) -> Option<f64> {
        match self.value {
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
    found: Vec<NamedConstant<'ast>>,
}

impl<'ast> ConstantCollector<'ast> {
    fn constants(syntax: &'ast syn::File) -> Vec<NamedConstant<'ast>> {
        let mut collector = Self::default();
        collector.visit_file(syntax);
        collector.found
    }

    fn collect(&mut self, name: &Ident, declared_type: &'ast Type, value: &'ast Expr) {
        self.found.push(NamedConstant {
            name: name.to_string(),
            declared_type,
            value,
        });
    }
}

impl<'ast> Visit<'ast> for ConstantCollector<'ast> {
    fn visit_item_const(&mut self, constant: &'ast ItemConst) {
        self.collect(&constant.ident, &constant.ty, &constant.expr);
        visit::visit_item_const(self, constant);
    }

    fn visit_impl_item_const(&mut self, constant: &'ast ImplItemConst) {
        self.collect(&constant.ident, &constant.ty, &constant.expr);
        visit::visit_impl_item_const(self, constant);
    }

    fn visit_trait_item_const(&mut self, constant: &'ast TraitItemConst) {
        if let Some((_, value)) = &constant.default {
            self.collect(&constant.ident, &constant.ty, value);
        }
        visit::visit_trait_item_const(self, constant);
    }
}

#[cfg(test)]
mod tests {
    use super::LimitConstants;
    use crate::loosened_limit::LoosenedLimit;
    use crate::parsed_source::ParsedSourceFixture;
    use crate::repeated_limit::RepeatedLimit;
    use crate::workspace::WorkspaceFixture;

    struct LimitCase;

    impl LimitCase {
        const FILE: &str = "xtask/src/gate.rs";

        fn limits(text: &str) -> LimitConstants {
            LimitConstants::of(&[ParsedSourceFixture::sample(Self::FILE, text)])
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
    fn a_raised_default_of_a_trait_constant_is_loosened() {
        assert_eq!(
            LimitCase::loosened(
                "trait Shape { const MAXIMUM_SIDES: usize = 5; }",
                "trait Shape { const MAXIMUM_SIDES: usize = 50; }"
            ),
            [LoosenedLimit::changed("MAXIMUM_SIDES", 5.0, 50.0)]
        );
    }

    #[test]
    fn a_trait_constant_without_a_default_is_no_limit() {
        let limits = LimitCase::limits("trait Shape { const MAXIMUM_SIDES: usize; }");
        assert_eq!(limits.count(), 0);
    }

    #[test]
    fn a_removed_limit_is_loosened() {
        assert_eq!(
            LimitCase::loosened("const MAXIMUM_METHODS: usize = 7;", ""),
            [LoosenedLimit::removed("MAXIMUM_METHODS", 7.0)]
        );
    }

    #[test]
    fn only_a_limit_defined_twice_is_repeated() {
        let limits = LimitCase::limits(
            "const MAXIMUM_CRAP: f64 = 8.0; const MAXIMUM_METHODS: usize = 7; struct Gate; impl Gate { const MAXIMUM_CRAP: f64 = 9.0; }",
        );
        assert_eq!(
            limits.repeated(),
            [RepeatedLimit::new("MAXIMUM_CRAP", &[8.0, 9.0])]
        );
    }

    #[test]
    fn a_limit_that_the_head_defines_twice_is_not_loosened() {
        assert_eq!(
            LimitCase::loosened(
                "const MAXIMUM_CRAP: f64 = 8.0;",
                "const MAXIMUM_CRAP: f64 = 8.0; mod loose { const MAXIMUM_CRAP: f64 = 9.0; }"
            ),
            []
        );
    }

    #[test]
    fn a_limit_that_the_base_defines_twice_holds_its_strictest_value() {
        let base = "const MAXIMUM_CRAP: f64 = 9.0; const MINIMUM_COVERAGE: f64 = 98.0; mod strict { const MAXIMUM_CRAP: f64 = 8.0; const MINIMUM_COVERAGE: f64 = 99.0; }";
        let head = "const MAXIMUM_CRAP: f64 = 9.0; const MINIMUM_COVERAGE: f64 = 98.0;";
        assert_eq!(
            LimitCase::loosened(base, head),
            [
                LoosenedLimit::changed("MAXIMUM_CRAP", 8.0, 9.0),
                LoosenedLimit::changed("MINIMUM_COVERAGE", 99.0, 98.0),
            ]
        );
    }

    #[test]
    fn a_tightened_an_unchanged_and_a_new_limit_are_not_loosened() {
        let base = "const MAXIMUM_METHODS: usize = 7; const MINIMUM_COVERAGE: f64 = 98.5; const MAXIMUM_CRAP: f64 = 8.0;";
        let head = "const MAXIMUM_METHODS: usize = 6; const MINIMUM_COVERAGE: f64 = 99.0; const MAXIMUM_CRAP: f64 = 8.0; const MAXIMUM_FIELDS: usize = 10;";
        assert_eq!(LimitCase::loosened(base, head), []);
    }

    #[test]
    fn only_numeric_constants_named_as_bounds_outside_test_code_are_limits() {
        let limits = LimitCase::limits(
            "const MAXIMUM_CRAP: f64 = 8.0; const RETRIES: usize = 3; const MAXIMUM_PREFIX: &str = \"MAXIMUM_\"; const MAXIMUM_WAIT: Duration = Duration::ZERO; #[cfg(test)] mod tests { const MAXIMUM_LINES: usize = 1; }",
        );
        assert_eq!(limits.count(), 1);
    }

    #[test]
    fn a_limit_that_is_not_a_literal_number_fails() {
        let source =
            ParsedSourceFixture::sample(LimitCase::FILE, "const MAXIMUM_CRAP: f64 = OTHER;");
        let failure = LimitConstants::of(&[source])
            .err()
            .expect("the limit is no number");
        assert_eq!(
            failure.to_string(),
            "`xtask/src/gate.rs` does not write the limit `MAXIMUM_CRAP` as a literal number"
        );
    }

    #[test]
    fn this_repository_defines_each_of_its_limits_once() {
        let limits = LimitConstants::read(WorkspaceFixture::repository_root())
            .expect("the repository reads");
        assert_eq!(limits.count(), 12);
        assert_eq!(limits.repeated(), []);
    }
}
