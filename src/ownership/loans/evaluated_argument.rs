use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;

pub struct EvaluatedArgument {
    pub evaluated_at: PointId,
    pub value: ArgumentValue,
}

pub enum ArgumentValue {
    Lent(PassedHoldings),
    Waiting(Holdings),
}
