use super::median::Median;

#[derive(Default)]
pub struct MemorySamples {
    kilobytes_by_moment: Vec<Vec<u64>>,
}

impl MemorySamples {
    pub fn record(&mut self, kilobytes_of_each_session: Vec<u64>) {
        self.kilobytes_by_moment.push(kilobytes_of_each_session);
    }

    pub fn median_session(&self) -> Option<f64> {
        Median::of(
            self.kilobytes_by_moment
                .iter()
                .flatten()
                .map(|kilobytes| *kilobytes as f64),
        )
    }

    pub fn peak_together(&self) -> Option<f64> {
        self.kilobytes_by_moment
            .iter()
            .map(|sessions| sessions.iter().sum::<u64>())
            .max()
            .filter(|peak| *peak > 0)
            .map(|peak| peak as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SamplesFixture;

    impl SamplesFixture {
        fn recorded(moments: &[&[u64]]) -> MemorySamples {
            let mut samples = MemorySamples::default();
            moments
                .iter()
                .for_each(|sessions| samples.record(sessions.to_vec()));
            samples
        }
    }

    #[test]
    fn the_median_covers_every_session_at_every_moment() {
        let samples = SamplesFixture::recorded(&[&[10, 50], &[], &[20, 60, 30]]);
        assert_eq!(samples.median_session(), Some(30.0));
    }

    #[test]
    fn the_peak_is_the_largest_sum_at_one_moment() {
        let samples = SamplesFixture::recorded(&[&[10, 50], &[90], &[20, 20]]);
        assert_eq!(samples.peak_together(), Some(90.0));
    }

    #[test]
    fn moments_without_a_session_give_no_memory() {
        let samples = SamplesFixture::recorded(&[&[], &[]]);
        assert_eq!(samples.median_session(), None);
        assert_eq!(samples.peak_together(), None);
    }
}
