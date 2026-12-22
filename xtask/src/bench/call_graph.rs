use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub struct RecordedCall<'text> {
    pub caller: &'text str,
    pub callee: &'text str,
    pub cost: u64,
}

#[derive(Default)]
pub struct CallGraph<'text> {
    calls: BTreeMap<&'text str, Vec<RecordedCall<'text>>>,
}

impl<'text> CallGraph<'text> {
    pub fn record(&mut self, call: RecordedCall<'text>) {
        self.calls.entry(call.caller).or_default().push(call);
    }

    pub fn cost_into(&self, function: &str) -> u64 {
        self.every_call()
            .filter(|call| call.callee == function)
            .map(|call| call.cost)
            .sum()
    }

    pub fn calls_made_outside(&self, is_inside: impl Fn(&str) -> bool) -> Vec<RecordedCall<'text>> {
        let mut waiting = self.uncalled_functions();
        waiting.retain(|function| !is_inside(function));
        let mut reached: BTreeSet<&str> = waiting.iter().copied().collect();
        let mut calls = Vec::new();
        while let Some(function) = waiting.pop() {
            for call in self.calls_of(function) {
                calls.push(*call);
                if !is_inside(call.callee) && reached.insert(call.callee) {
                    waiting.push(call.callee);
                }
            }
        }
        calls
    }

    fn uncalled_functions(&self) -> Vec<&'text str> {
        let called: BTreeSet<&str> = self.every_call().map(|call| call.callee).collect();
        self.calls
            .keys()
            .copied()
            .filter(|function| !called.contains(function))
            .collect()
    }

    fn calls_of(&self, function: &str) -> &[RecordedCall<'text>] {
        self.calls.get(function).map_or(&[], Vec::as_slice)
    }

    fn every_call(&self) -> impl Iterator<Item = &RecordedCall<'text>> {
        self.calls.values().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CallGraphFixture;

    impl CallGraphFixture {
        fn callees_outside(calls: &[(&'static str, &'static str)]) -> Vec<&'static str> {
            let mut graph = CallGraph::default();
            for (caller, callee) in calls {
                graph.record(RecordedCall {
                    caller,
                    callee,
                    cost: 1,
                });
            }
            let mut callees: Vec<&str> = graph
                .calls_made_outside(|function| function.starts_with("stage"))
                .iter()
                .map(|call| call.callee)
                .collect();
            callees.sort_unstable();
            callees
        }
    }

    #[test]
    fn leaves_out_the_calls_below_a_function_that_is_inside() {
        let callees = CallGraphFixture::callees_outside(&[
            ("main", "stage lint"),
            ("stage lint", "callback"),
            ("callback", "stage check"),
        ]);
        assert_eq!(callees, ["stage lint"]);
    }

    #[test]
    fn keeps_each_call_of_a_function_that_calls_itself_once() {
        let callees = CallGraphFixture::callees_outside(&[
            ("main", "walk"),
            ("walk", "walk"),
            ("walk", "stage check"),
        ]);
        assert_eq!(callees, ["stage check", "walk", "walk"]);
    }

    #[test]
    fn leaves_out_the_calls_of_an_uncalled_function_that_is_inside() {
        let callees = CallGraphFixture::callees_outside(&[("stage lint", "callback")]);
        assert_eq!(callees, Vec::<&str>::new());
    }
}
