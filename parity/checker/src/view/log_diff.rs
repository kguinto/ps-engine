//! Lines up Showdown's log of a step with the engine's, to show them side by side.
//!
//! Lines are matched so that as many as possible are the same, in order. So a line that only
//! one of them has leaves a gap, rather than making every line after it look different. The
//! checker still decides which difference is first: it compares line by line.

/// A line from each log, by its place in it. One of them can be missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pair {
    pub showdown: Option<usize>,
    pub engine: Option<usize>,
}

/// Above this many comparisons, lines are paired by their place alone. No real step comes
/// close, but what's in a view can come from a pull request.
const MOST_COMPARISONS: usize = 4_000_000;

/// Pairs up the lines. Lines that differ in the same place are paired with each other.
pub(super) fn pair_up(showdown: &[&str], engine: &[&str]) -> Vec<Pair> {
    let (rows, columns) = (showdown.len(), engine.len());
    let mut same = Vec::new();
    if rows.saturating_mul(columns) <= MOST_COMPARISONS {
        // `longest[a][b]` is how many lines can be matched from `a` and `b` on.
        let mut longest = vec![vec![0_u32; columns + 1]; rows + 1];
        for a in (0..rows).rev() {
            for b in (0..columns).rev() {
                longest[a][b] = if showdown[a] == engine[b] {
                    longest[a + 1][b + 1] + 1
                } else {
                    longest[a + 1][b].max(longest[a][b + 1])
                };
            }
        }
        let (mut a, mut b) = (0, 0);
        while a < rows && b < columns {
            if showdown[a] == engine[b] {
                same.push((a, b));
                a += 1;
                b += 1;
            } else if longest[a + 1][b] >= longest[a][b + 1] {
                a += 1;
            } else {
                b += 1;
            }
        }
    }
    let mut pairs = Vec::new();
    let (mut a, mut b) = (0, 0);
    for (next_a, next_b) in same.into_iter().chain([(rows, columns)]) {
        // What's between two matches differs, so it goes side by side.
        while a < next_a || b < next_b {
            pairs.push(Pair {
                showdown: (a < next_a).then_some(a),
                engine: (b < next_b).then_some(b),
            });
            a = (a + 1).min(next_a);
            b = (b + 1).min(next_b);
        }
        if next_a < rows && next_b < columns {
            pairs.push(Pair {
                showdown: Some(next_a),
                engine: Some(next_b),
            });
            a += 1;
            b += 1;
        }
    }
    pairs
}

/// Splits a line into what it shares with another at the start, what differs, and what it
/// shares at the end.
pub(super) fn split_difference<'a>(line: &'a str, other: &str) -> [&'a str; 3] {
    let start: usize = line
        .chars()
        .zip(other.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let end: usize = line[start..]
        .chars()
        .rev()
        .zip(other[start..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let end = line.len() - end;
    [&line[..start], &line[start..end], &line[end..]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(showdown: &str, engine: &str) -> Vec<(Option<usize>, Option<usize>)> {
        let lines = |text: &'static str| text.split_terminator(' ').collect::<Vec<_>>();
        let leak = |text: &str| -> &'static str { Box::leak(text.to_owned().into_boxed_str()) };
        pair_up(&lines(leak(showdown)), &lines(leak(engine)))
            .into_iter()
            .map(|pair| (pair.showdown, pair.engine))
            .collect()
    }

    #[test]
    fn a_missing_line_leaves_a_gap() {
        assert_eq!(
            pairs("a b c d", "a c d"),
            [
                (Some(0), Some(0)),
                (Some(1), None),
                (Some(2), Some(1)),
                (Some(3), Some(2))
            ]
        );
        assert_eq!(pairs("a", "a b"), [(Some(0), Some(0)), (None, Some(1))]);
    }

    #[test]
    fn different_lines_go_side_by_side() {
        assert_eq!(
            pairs("a x c", "a y c"),
            [(Some(0), Some(0)), (Some(1), Some(1)), (Some(2), Some(2))]
        );
        assert_eq!(pairs("x", ""), [(Some(0), None)]);
        assert_eq!(pairs("", ""), []);
    }

    #[test]
    fn huge_logs_are_paired_by_place() {
        let (a, b) = (vec!["a"; 3000], vec!["a"; 2999]);
        let pairs = pair_up(&a, &b);
        assert_eq!(pairs.len(), 3000);
        assert_eq!(pairs[2999].engine, None);
    }

    #[test]
    fn only_the_part_that_differs_is_split_out() {
        assert_eq!(
            split_difference("|p2a|183/235", "|p2a|195/235"),
            ["|p2a|1", "83", "/235"]
        );
        assert_eq!(split_difference("aaa", "aa"), ["aa", "a", ""]);
        assert_eq!(split_difference("é1", "é2"), ["é", "1", ""]);
        assert_eq!(split_difference("é", "è"), ["", "é", ""]);
    }
}
