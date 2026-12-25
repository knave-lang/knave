use rustc_hash::FxHashSet;

use super::arrival::{Arrival, Moment};

pub(super) struct TypingSchedule<T> {
    sequences: Vec<Sequence<T>>,
}

struct Sequence<T> {
    current: Option<usize>,
    typed: FxHashSet<usize>,
    postponed: Vec<(usize, T)>,
}

impl<T> TypingSchedule<T> {
    pub(super) fn new() -> Self {
        Self {
            sequences: Vec::new(),
        }
    }

    pub(super) fn open(&mut self) {
        self.sequences.push(Sequence {
            current: None,
            typed: FxHashSet::default(),
            postponed: Vec::new(),
        });
    }

    pub(super) fn begin(&mut self, position: usize, arrival: Arrival) -> Arrival {
        let depth = self.sequences.len() - 1;
        self.sequences[depth].current = Some(position);
        let moment = match arrival {
            Arrival::Now => return Arrival::Now,
            Arrival::Completed => Moment::new(depth, position),
            Arrival::Beside(other) => Moment::new(depth, other),
            Arrival::At(moment) => moment,
        };
        if self.has_passed(moment) {
            Arrival::Now
        } else {
            Arrival::At(moment)
        }
    }

    pub(super) fn ends_an_enclosing_part(&self, arrival: Arrival) -> bool {
        matches!(arrival, Arrival::At(moment)
            if self.sequences[moment.depth()].current == Some(moment.position()))
    }

    fn has_passed(&self, moment: Moment) -> bool {
        (self.sequences[moment.depth()].typed).contains(&moment.position())
    }

    pub(super) fn postpone(&mut self, moment: Moment, effect: T) {
        (self.sequences[moment.depth()].postponed).push((moment.position(), effect));
    }

    pub(super) fn finish(&mut self, position: usize) -> Vec<T> {
        let sequence = (self.sequences.last_mut()).expect("a finished part has an open sequence");
        sequence.typed.insert(position);
        let (due, postponed) = std::mem::take(&mut sequence.postponed)
            .into_iter()
            .partition(|(awaited, _)| *awaited == position);
        sequence.postponed = postponed;
        Self::effects(due)
    }

    pub(super) fn close(&mut self) {
        self.sequences.pop();
    }

    fn effects(due: Vec<(usize, T)>) -> Vec<T> {
        due.into_iter().map(|(_, effect)| effect).collect()
    }
}
