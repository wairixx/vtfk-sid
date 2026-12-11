//! Reading fragments of the mission log: decoding them and picking coordinates.

/// Returns the decoded fragment followed by the original one.
pub fn decode_fragment(log: String) -> String {
    // `process` only borrows `log`, so it is still ours for the second use below.
    let decoded = process(&log);
    format!("{} / оригінал: {}", decoded, log)
}

fn process(s: &str) -> String {
    s.to_uppercase()
}

/// Returns the longer of two coordinates. The result borrows from `a` or from `b`,
/// so `'a` ties it to both: it is valid only while both inputs are still alive.
pub fn pick_longer_coordinate<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() {
        a
    } else {
        b
    }
}

/// Decodes every fragment in order. Each fragment is only read, so iterating over
/// borrowed items is enough: the only new allocation is the uppercase result.
pub fn decode_all(fragments: Vec<String>) -> Vec<String> {
    fragments.iter().map(|f| f.to_uppercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Sample mission log lines; the benchmark repeats them to get a large input.
    const FIXTURE: &str = include_str!("../fixtures/mission-log.txt");
    const BENCH_LINES: usize = 50_000;
    const BENCH_RUNS: usize = 15;

    /// The version from the starter code, kept only to compare speed and output.
    fn decode_all_cloning(fragments: Vec<String>) -> Vec<String> {
        let mut result = Vec::new();
        for f in fragments.clone() {
            let up = f.clone().to_uppercase();
            result.push(up.clone());
        }
        result
    }

    fn fixture_lines(count: usize) -> Vec<String> {
        FIXTURE
            .lines()
            .filter(|line| !line.trim().is_empty())
            .cycle()
            .take(count)
            .map(String::from)
            .collect()
    }

    /// Fastest of several runs, so one slow run does not skew the result.
    /// The input copy for each run is made before the timer starts.
    fn best_time(lines: &[String], run: fn(Vec<String>) -> Vec<String>) -> Duration {
        (0..BENCH_RUNS)
            .map(|_| {
                let input = lines.to_vec();
                let t = Instant::now();
                let out = run(input);
                let elapsed = t.elapsed();
                assert_eq!(out.len(), lines.len());
                elapsed
            })
            .min()
            .unwrap()
    }

    #[test]
    fn decode_fragment_smoke() {
        let out = decode_fragment(String::from("b7-coords"));
        assert!(out.contains("B7-COORDS"), "немає декодованого: {out}");
        assert!(out.contains("b7-coords"), "немає оригіналу: {out}");
    }

    #[test]
    fn picks_the_longer_one() {
        assert_eq!(pick_longer_coordinate("50.45N", "30.5234E"), "30.5234E");
    }

    #[test]
    fn picks_the_first_one_on_equal_length() {
        assert_eq!(pick_longer_coordinate("50.4501N", "30.5234E"), "50.4501N");
    }

    #[test]
    fn longer_coordinate_outlives_the_call() {
        let a = String::from("50.4501N");
        let b = String::from("30.5E");
        let longer = pick_longer_coordinate(&a, &b);
        // `longer` is still usable here because `a` and `b` are still alive.
        assert_eq!(longer, "50.4501N");
    }

    #[test]
    fn decode_all_keeps_order_and_case() {
        let out = decode_all(vec![String::from("a1"), String::from("b2")]);
        assert_eq!(out, vec![String::from("A1"), String::from("B2")]);
    }

    #[test]
    fn decode_all_matches_cloning_version_on_fixture() {
        let lines = fixture_lines(1_000);
        assert_eq!(decode_all(lines.clone()), decode_all_cloning(lines));
    }

    /// Run with: cargo test --release bench_decode_all -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_decode_all() {
        let lines = fixture_lines(BENCH_LINES);
        let before = best_time(&lines, decode_all_cloning);
        let after = best_time(&lines, decode_all);
        println!("рядків: {BENCH_LINES}, прогонів: {BENCH_RUNS}");
        println!("до (з .clone()):  {before:?}");
        println!("після (позики):   {after:?}");
        println!(
            "пришвидшення:     {:.2}x",
            before.as_secs_f64() / after.as_secs_f64()
        );
    }
}
