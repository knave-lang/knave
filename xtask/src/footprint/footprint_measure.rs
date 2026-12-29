use super::unit::Unit;

#[derive(Debug, PartialEq)]
pub struct FootprintMeasure {
    name: &'static str,
    conditions: &'static str,
    unit: Unit,
    target: f64,
}

impl FootprintMeasure {
    pub const CYCLE_CPU: Self = Self {
        name: "CPU of `check` and `test` on `warehouse`",
        conditions: Self::BATCH_OF_TEN,
        unit: Unit::Milliseconds,
        target: 250.0,
    };
    pub const LARGEST_PROCESS: Self = Self {
        name: "largest process of the same cycle",
        conditions: Self::BATCH_OF_TEN,
        unit: Unit::Megabytes,
        target: 32.0,
    };
    pub const SESSION_MEMORY: Self = Self {
        name: "PSS per session",
        conditions: Self::BATCH_OF_TEN,
        unit: Unit::Megabytes,
        target: 12.0,
    };
    pub const MEMORY_TOGETHER: Self = Self {
        name: "PSS of 30 sessions together",
        conditions: "30 at once",
        unit: Unit::Megabytes,
        target: 400.0,
    };
    pub const DISK: Self = Self {
        name: "disk per worktree beyond the sources",
        conditions: "after `check`, `test`, `run`, `eval` and `task`",
        unit: Unit::Bytes,
        target: 0.0,
    };
    pub const START_UP: Self = Self {
        name: "CPU of `interpret` on `hello`",
        conditions: Self::ALONE,
        unit: Unit::Milliseconds,
        target: 25.0,
    };
    pub const WORK_RATIO: Self = Self {
        name: "work ratio of the compute-bound programs",
        conditions: Self::ALONE,
        unit: Unit::Times,
        target: 30.0,
    };
    pub const PRIVATE_HEAP: Self = Self {
        name: "private heap of `check` on `warehouse`",
        conditions: Self::ALONE,
        unit: Unit::Megabytes,
        target: 4.0,
    };

    const BATCH_OF_TEN: &'static str = "at a batch of 10";
    const ALONE: &'static str = "alone";

    pub fn is_met_by(&self, amount: f64) -> bool {
        amount <= self.target
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn conditions(&self) -> &'static str {
        self.conditions
    }

    pub fn written(&self, amount: f64) -> String {
        self.unit.written(amount)
    }

    pub fn written_target(&self) -> String {
        self.written(self.target)
    }
}
