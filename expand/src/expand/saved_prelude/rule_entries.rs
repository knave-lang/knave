use crate::core::{BindingArena, BindingId, CoreModule};

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct RuleEntries {
    check: BindingId,
    check_module: BindingId,
    kept: BindingId,
    names: BindingId,
    tests: BindingId,
}

impl RuleEntries {
    const CHECK: &str = "check-rule";
    const CHECK_MODULE: &str = "check-module";
    const KEPT: &str = "kept-definition?";
    pub const NAMES: &str = "rule-names";
    pub const TESTS: &str = "test-functions";

    pub(super) fn exported_by(lint: &CoreModule, bindings: &BindingArena) -> Self {
        let export_named = |name: &str| {
            lint.exports()
                .binding_named(name, bindings)
                .expect("the lint module exports its entries")
        };
        Self {
            check: export_named(Self::CHECK),
            check_module: export_named(Self::CHECK_MODULE),
            kept: export_named(Self::KEPT),
            names: export_named(Self::NAMES),
            tests: export_named(Self::TESTS),
        }
    }

    pub fn check(&self) -> BindingId {
        self.check
    }

    pub fn check_module(&self) -> BindingId {
        self.check_module
    }

    pub fn kept(&self) -> BindingId {
        self.kept
    }

    pub fn names(&self) -> BindingId {
        self.names
    }

    pub fn tests(&self) -> BindingId {
        self.tests
    }

    pub fn bindings(&self) -> [BindingId; 5] {
        [
            self.check,
            self.check_module,
            self.kept,
            self.names,
            self.tests,
        ]
    }
}
