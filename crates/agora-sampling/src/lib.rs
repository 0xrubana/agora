//! M07 Sampling algorithms, free of I/O.
//!
//! Every draw depends only on the frame, the parameters, and the seed, so it can be repeated
//! exactly. Any change that alters the results must bump [`ALGORITHM`].

use sha2::{Digest, Sha256};

pub const ALGORITHM: &str = "agora-1";

/// Random generator based on SHA-256(seed, counter). Deliberately simple, so it is easy to rewrite
/// in other statistics software for verification.
pub struct Rng {
    seed: [u8; 32],
    counter: u64,
}

impl Rng {
    /// `label` separates parts of a draw, for example a stratum or block code, so a single block
    /// can be drawn on its own with the same result.
    pub fn new(seed: u64, label: &str) -> Self {
        let mut hash = Sha256::new();
        hash.update(seed.to_be_bytes());
        hash.update(label.as_bytes());
        Rng {
            seed: hash.finalize().into(),
            counter: 0,
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut hash = Sha256::new();
        hash.update(self.seed);
        hash.update(self.counter.to_be_bytes());
        self.counter += 1;
        let bytes: [u8; 32] = hash.finalize().into();
        u64::from_be_bytes(bytes[..8].try_into().expect("eight bytes"))
    }

    /// Uniform on [0, 1).
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform on 0..n, without modulo bias.
    fn below(&mut self, n: u64) -> u64 {
        let zone = u64::MAX - u64::MAX % n;
        loop {
            let value = self.next_u64();
            if value < zone {
                return value % n;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    /// Position in the frame.
    pub index: usize,
    /// Probability of being selected as a main sample.
    pub probability: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub main: Vec<Pick>,
    /// Reserves, in order of use. Their probability follows the main unit they eventually replace.
    pub reserve: Vec<usize>,
}

/// Simple random sampling without replacement.
pub fn simple(rng: &mut Rng, total: usize, n: usize, reserve: usize) -> Selection {
    let n = n.min(total);
    let order = shuffle(rng, (0..total).collect(), n + reserve);
    let probability = n as f64 / total.max(1) as f64;
    let mut main: Vec<Pick> = order[..n]
        .iter()
        .map(|&index| Pick { index, probability })
        .collect();
    main.sort_by_key(|p| p.index);
    Selection {
        main,
        reserve: order[n..].to_vec(),
    }
}

/// Fisher-Yates for the first `n` positions only.
fn shuffle(rng: &mut Rng, mut items: Vec<usize>, n: usize) -> Vec<usize> {
    let n = n.min(items.len());
    for i in 0..n {
        let j = i + rng.below((items.len() - i) as u64) as usize;
        items.swap(i, j);
    }
    items.truncate(n);
    items
}

fn with_reserve(rng: &mut Rng, main: Vec<Pick>, total: usize, reserve: usize) -> Selection {
    let mut taken = vec![false; total];
    main.iter().for_each(|p| taken[p.index] = true);
    let rest = (0..total).filter(|i| !taken[*i]).collect();
    Selection {
        reserve: shuffle(rng, rest, reserve),
        main,
    }
}

/// Systematic with a fractional interval, so the probability is exactly n/N for any N.
pub fn systematic(rng: &mut Rng, total: usize, n: usize, reserve: usize) -> Selection {
    let n = n.min(total);
    if n == 0 {
        return Selection::default();
    }
    let interval = total as f64 / n as f64;
    let start = rng.unit() * interval;
    let pick = |i: usize| Pick {
        index: ((start + i as f64 * interval) as usize).min(total - 1),
        probability: n as f64 / total as f64,
    };
    with_reserve(rng, (0..n).map(pick).collect(), total, reserve)
}

/// Systematic PPS: probability proportional to size, `n × size / total`. Units whose probability
/// reaches one are taken with certainty, then the rest is drawn again from the remaining units.
/// Units of size zero cannot be selected.
pub fn pps_systematic(rng: &mut Rng, sizes: &[f64], n: usize, reserve: usize) -> Selection {
    let eligible = sizes.iter().filter(|s| **s > 0.0).count();
    let n = n.min(eligible);
    let mut certain = vec![false; sizes.len()];
    loop {
        let left = n - certain.iter().filter(|c| **c).count();
        let rest = |certain: &[bool]| -> f64 {
            sizes
                .iter()
                .zip(certain)
                .filter(|(_, c)| !**c)
                .map(|(s, _)| s)
                .sum()
        };
        let total = rest(&certain);
        let mut grew = false;
        for (index, size) in sizes.iter().enumerate() {
            if !certain[index] && *size > 0.0 && left as f64 * size >= total {
                certain[index] = true;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    let left = n - certain.iter().filter(|c| **c).count();
    let total: f64 = sizes
        .iter()
        .zip(&certain)
        .filter(|(_, c)| !**c)
        .map(|(s, _)| s)
        .sum();
    let interval = total / left.max(1) as f64;
    let mut next = rng.unit() * interval;
    let (mut cumulative, mut drawn) = (0.0, 0);
    let mut main = vec![];
    let mut last = None;
    for (index, size) in sizes.iter().enumerate() {
        if certain[index] {
            main.push(Pick {
                index,
                probability: 1.0,
            });
            continue;
        }
        if *size > 0.0 {
            last = Some(index);
        }
        cumulative += size;
        if drawn < left && next < cumulative {
            main.push(Pick {
                index,
                probability: left as f64 * size / total,
            });
            drawn += 1;
            next += interval;
        }
    }
    // Rounding can put the last point exactly at the edge.
    if let Some(index) = last.filter(|i| drawn < left && main.iter().all(|p| p.index != *i)) {
        main.push(Pick {
            index,
            probability: left as f64 * sizes[index] / total,
        });
        main.sort_by_key(|p| p.index);
    }
    let mut selection = with_reserve(rng, main, sizes.len(), sizes.len());
    selection.reserve.retain(|i| sizes[*i] > 0.0);
    selection.reserve.truncate(reserve);
    selection
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reported probability must equal the actual selection frequency.
    fn frequencies(total: usize, draw: impl Fn(&mut Rng) -> Selection) {
        let runs = 20_000;
        let mut counts = vec![0u32; total];
        let mut stated = vec![None; total];
        for seed in 0..runs {
            for pick in draw(&mut Rng::new(seed, "uji")).main {
                counts[pick.index] += 1;
                stated[pick.index] = Some(pick.probability);
            }
        }
        for (index, count) in counts.iter().enumerate() {
            let p = stated[index].unwrap_or(0.0);
            let seen = f64::from(*count) / runs as f64;
            let error = 4.5 * (p * (1.0 - p) / runs as f64).sqrt() + 1e-9;
            assert!((seen - p).abs() <= error, "unit {index}: {seen} is not {p}");
        }
    }

    #[test]
    fn probability_matches_frequency() {
        frequencies(10, |rng| simple(rng, 10, 3, 2));
        frequencies(10, |rng| systematic(rng, 10, 3, 2));
        let sizes = [10.0, 0.0, 25.0, 40.0, 5.0, 60.0, 12.0, 33.0];
        frequencies(8, |rng| pps_systematic(rng, &sizes, 3, 1));
        // One very large unit becomes a certainty selection.
        frequencies(4, |rng| {
            pps_systematic(rng, &[1000.0, 10.0, 20.0, 30.0], 2, 0)
        });
    }

    #[test]
    fn exact_count_without_duplicates() {
        for seed in 0..500 {
            let sizes: Vec<f64> = (0..37).map(|i| f64::from(i % 7) * 3.1).collect();
            let mut draws = vec![
                simple(&mut Rng::new(seed, "a"), 37, 9, 5),
                systematic(&mut Rng::new(seed, "b"), 37, 9, 5),
            ];
            draws.push(pps_systematic(&mut Rng::new(seed, "c"), &sizes, 9, 5));
            for s in draws {
                assert_eq!((s.main.len(), s.reserve.len()), (9, 5));
                let mut all: Vec<usize> = s.main.iter().map(|p| p.index).chain(s.reserve).collect();
                all.sort_unstable();
                all.dedup();
                assert_eq!(all.len(), 14);
            }
        }
        assert_eq!(simple(&mut Rng::new(1, ""), 3, 10, 10).main.len(), 3);
        assert_eq!(
            systematic(&mut Rng::new(1, ""), 0, 5, 5),
            Selection::default()
        );
        assert_eq!(
            pps_systematic(&mut Rng::new(1, ""), &[0.0, 0.0], 1, 1),
            Selection::default()
        );
    }

    #[test]
    fn weights_estimate_the_total() {
        // The mean of the Horvitz-Thompson estimator approaches the true total.
        let sizes: Vec<f64> = (1..=30).map(f64::from).collect();
        let values: Vec<f64> = sizes.iter().map(|s| s * 2.0 + 5.0).collect();
        let truth: f64 = values.iter().sum();
        let runs = 5000;
        let mean = (0..runs)
            .map(|seed| {
                let s = pps_systematic(&mut Rng::new(seed, "ht"), &sizes, 6, 0);
                s.main
                    .iter()
                    .map(|p| values[p.index] / p.probability)
                    .sum::<f64>()
            })
            .sum::<f64>()
            / runs as f64;
        assert!((mean / truth - 1.0).abs() < 0.01, "{mean} is not {truth}");
    }

    #[test]
    fn same_seed_gives_same_result() {
        // These numbers pin the agora-1 algorithm. If they change, bump ALGORITHM.
        let picks = |s: Selection| s.main.iter().map(|p| p.index).collect::<Vec<_>>();
        let first = simple(&mut Rng::new(2027, "blok"), 100, 5, 3);
        assert_eq!(first, simple(&mut Rng::new(2027, "blok"), 100, 5, 3));
        assert_ne!(
            picks(first),
            picks(simple(&mut Rng::new(2028, "blok"), 100, 5, 3))
        );
        assert_eq!(Rng::new(1, "x").next_u64(), KEY);
    }

    /// First eight bytes of SHA-256(SHA-256(1u64be || "x") || 0u64be), computed with Python.
    const KEY: u64 = 285005309532082504;
}
