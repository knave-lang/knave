use super::rule_call::RuleCall;
use crate::reader::Form;

pub struct RuleRun {
    pub rule: Form,
    pub call: RuleCall,
}
