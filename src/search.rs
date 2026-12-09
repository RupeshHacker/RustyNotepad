/// Checks whether a UTF-16 code unit is an ASCII/Unicode word character (`[A-Za-z0-9_]`).
fn is_word_unit(u: u16) -> bool {
    (u >= b'a' as u16 && u <= b'z' as u16)
        || (u >= b'A' as u16 && u <= b'Z' as u16)
        || (u >= b'0' as u16 && u <= b'9' as u16)
        || u == b'_' as u16
}

fn eq_unit(a: u16, b: u16, match_case: bool) -> bool {
    if match_case {
        a == b
    } else {
        let la = if a >= b'A' as u16 && a <= b'Z' as u16 { a + 32 } else { a };
        let lb = if b >= b'A' as u16 && b <= b'Z' as u16 { b + 32 } else { b };
        la == lb
    }
}

fn matches_at(units: &[u16], query: &[u16], pos: usize, match_case: bool, whole_word: bool) -> bool {
    if pos + query.len() > units.len() {
        return false;
    }
    for i in 0..query.len() {
        if !eq_unit(units[pos + i], query[i], match_case) {
            return false;
        }
    }
    if whole_word {
        let left_ok = pos == 0 || !is_word_unit(units[pos - 1]);
        let right_ok = pos + query.len() == units.len() || !is_word_unit(units[pos + query.len()]);
        if !left_ok || !right_ok {
            return false;
        }
    }
    true
}

/// Finds the next (or previous, if `down == false`) occurrence of `query` in `units`
/// starting from `start`, wrapping around once if needed.
/// Returns `Some((start_idx, end_idx))` in RichEdit UTF-16 code unit coordinates.
pub fn find_next_match(
    units: &[u16],
    query: &[u16],
    start: usize,
    down: bool,
    match_case: bool,
    whole_word: bool,
) -> Option<(usize, usize)> {
    if query.is_empty() || units.len() < query.len() {
        return None;
    }
    let max_start = units.len() - query.len();

    if down {
        let from = start.min(units.len());
        for pos in from..=max_start {
            if matches_at(units, query, pos, match_case, whole_word) {
                return Some((pos, pos + query.len()));
            }
        }
        for pos in 0..from.min(max_start + 1) {
            if matches_at(units, query, pos, match_case, whole_word) {
                return Some((pos, pos + query.len()));
            }
        }
    } else {
        let from = start.min(max_start + 1);
        for pos in (0..from).rev() {
            if matches_at(units, query, pos, match_case, whole_word) {
                return Some((pos, pos + query.len()));
            }
        }
        for pos in (from..=max_start).rev() {
            if matches_at(units, query, pos, match_case, whole_word) {
                return Some((pos, pos + query.len()));
            }
        }
    }

    None
}

/// Checks if the slice `units[sel_start..sel_end]` matches `query` under the given options.
pub fn selection_matches(
    units: &[u16],
    sel_start: usize,
    sel_end: usize,
    query: &[u16],
    match_case: bool,
    whole_word: bool,
) -> bool {
    if query.is_empty() || sel_end <= sel_start || sel_end - sel_start != query.len() {
        return false;
    }
    matches_at(units, query, sel_start, match_case, whole_word)
}

/// Replaces all occurrences of `query` with `replacement` in `text`, returning `(new_text, count)`.
pub fn replace_all_text(
    text: &str,
    query: &str,
    replacement: &str,
    match_case: bool,
    whole_word: bool,
) -> (String, usize) {
    if query.is_empty() {
        return (text.to_string(), 0);
    }

    let units: Vec<u16> = text.encode_utf16().collect();
    let q_units: Vec<u16> = query.encode_utf16().collect();
    let r_units: Vec<u16> = replacement.encode_utf16().collect();

    if units.len() < q_units.len() {
        return (text.to_string(), 0);
    }

    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut count = 0usize;
    let mut i = 0usize;

    while i <= units.len() - q_units.len() {
        if matches_at(&units, &q_units, i, match_case, whole_word) {
            out.extend_from_slice(&r_units);
            i += q_units.len();
            count += 1;
        } else {
            out.push(units[i]);
            i += 1;
        }
    }
    while i < units.len() {
        out.push(units[i]);
        i += 1;
    }

    (String::from_utf16_lossy(&out), count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn find_case_insensitive_and_wrap() {
        let text = u("Hello world, hello Rust");
        let q = u("hello");
        assert_eq!(find_next_match(&text, &q, 0, true, false, false), Some((0, 5)));
        assert_eq!(find_next_match(&text, &q, 1, true, false, false), Some((13, 18)));
        assert_eq!(find_next_match(&text, &q, 18, true, false, false), Some((0, 5)));
    }

    #[test]
    fn find_whole_word_and_case_sensitive() {
        let text = u("foo foobar Foo foo_bar foo");
        let q = u("foo");
        assert_eq!(find_next_match(&text, &q, 0, true, true, true), Some((0, 3)));
        assert_eq!(find_next_match(&text, &q, 3, true, true, true), Some((23, 26)));
    }

    #[test]
    fn replace_all_counts_and_replaces() {
        let (out, count) = replace_all_text("Cat sat on cat mat", "cat", "dog", false, true);
        assert_eq!(count, 2);
        assert_eq!(out, "dog sat on dog mat");
    }
}
