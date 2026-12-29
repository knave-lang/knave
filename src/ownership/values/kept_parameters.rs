use rustc_hash::{FxHashMap, FxHashSet};

use super::function_parameter::FunctionParameter;

pub(super) struct KeptParameters {
    kept: FxHashSet<FunctionParameter>,
    passers: FxHashMap<FunctionParameter, Vec<FunctionParameter>>,
}

impl KeptParameters {
    pub(super) fn among(
        candidates: Vec<(FunctionParameter, FxHashSet<FunctionParameter>)>,
    ) -> FxHashSet<FunctionParameter> {
        let mut parameters = Self {
            kept: candidates.iter().map(|(passer, _)| *passer).collect(),
            passers: FxHashMap::default(),
        };
        for (passer, receivers) in candidates {
            for receiver in receivers {
                parameters.passers.entry(receiver).or_default().push(passer);
            }
        }
        parameters.drop_passers_of_unkept();
        parameters.kept
    }

    fn drop_passers_of_unkept(&mut self) {
        let mut unkept: Vec<FunctionParameter> = (self.passers.keys().copied())
            .filter(|receiver| !self.kept.contains(receiver))
            .collect();
        while let Some(receiver) = unkept.pop() {
            let passers = self.passers.remove(&receiver).unwrap_or_default();
            unkept.extend((passers.into_iter()).filter(|passer| self.kept.remove(passer)));
        }
    }
}
