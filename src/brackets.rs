/// Result of checking for a matching bracket around the caret.
#[derive(Debug, PartialEq, Eq)]
pub enum CaretBracket {
    None,
    Matched { open: usize, close: usize },
    Unmatched { pos: usize },
}

/// Summary of unclosed/unmatched brackets across the entire document.
#[derive(Debug, PartialEq, Eq)]
pub struct BracketScan {
    /// Positions (in RichEdit UTF-16 code units) of all unmatched brackets in the document.
    pub unmatched_positions: Vec<usize>,
    /// 1-based line number of the first unclosed opening bracket (or unmatched closing bracket), if any.
    pub first_unmatched_line: Option<usize>,
}

fn is_open(ch: u16) -> bool {
    ch == b'(' as u16 || ch == b'[' as u16 || ch == b'{' as u16
}

fn is_close(ch: u16) -> bool {
    ch == b')' as u16 || ch == b']' as u16 || ch == b'}' as u16
}

fn matching_of(ch: u16) -> Option<u16> {
    match ch as u8 {
        b'(' => Some(b')' as u16),
        b')' => Some(b'(' as u16),
        b'[' => Some(b']' as u16),
        b']' => Some(b'[' as u16),
        b'{' => Some(b'}' as u16),
        b'}' => Some(b'{' as u16),
        _ => None,
    }
}

/// Converts `GetWindowTextW` UTF-16 text (`\r\n` line endings) into RichEdit-aligned
/// UTF-16 code units (`\r` per line ending, matching `EM_EXGETSEL` / `EM_EXSETSEL` offsets).
pub fn to_richedit_units(wide: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(wide.len());
    let mut i = 0;
    while i < wide.len() {
        if wide[i] == b'\r' as u16 && i + 1 < wide.len() && wide[i + 1] == b'\n' as u16 {
            out.push(b'\r' as u16);
            i += 2;
        } else {
            out.push(wide[i]);
            i += 1;
        }
    }
    out
}

/// Finds a bracket at `caret - 1` or `caret` and locates its matching pair.
pub fn find_caret_bracket(units: &[u16], caret: usize) -> CaretBracket {
    let candidate = if caret > 0 && caret <= units.len() && (is_open(units[caret - 1]) || is_close(units[caret - 1])) {
        Some(caret - 1)
    } else if caret < units.len() && (is_open(units[caret]) || is_close(units[caret])) {
        Some(caret)
    } else {
        None
    };

    let Some(pos) = candidate else {
        return CaretBracket::None;
    };

    let ch = units[pos];
    let Some(target) = matching_of(ch) else {
        return CaretBracket::None;
    };

    if is_open(ch) {
        let mut depth = 0usize;
        for i in pos..units.len() {
            if units[i] == ch {
                depth += 1;
            } else if units[i] == target {
                depth -= 1;
                if depth == 0 {
                    return CaretBracket::Matched { open: pos, close: i };
                }
            }
        }
        CaretBracket::Unmatched { pos }
    } else {
        let mut depth = 0usize;
        for i in (0..=pos).rev() {
            if units[i] == ch {
                depth += 1;
            } else if units[i] == target {
                depth -= 1;
                if depth == 0 {
                    return CaretBracket::Matched { open: i, close: pos };
                }
            }
        }
        CaretBracket::Unmatched { pos }
    }
}

/// Scans the entire document for any unclosed or unmatched brackets.
pub fn scan_unmatched_brackets(units: &[u16]) -> BracketScan {
    let mut stack: Vec<(u16, usize, usize)> = Vec::new();
    let mut unmatched: Vec<(usize, usize)> = Vec::new();
    let mut line = 1usize;

    for (i, &ch) in units.iter().enumerate() {
        if ch == b'\r' as u16 || ch == b'\n' as u16 {
            // In RichEdit-aligned units, `\r\n` has already been collapsed to `\r`.
            line += 1;
            continue;
        }
        if is_open(ch) {
            stack.push((ch, i, line));
        } else if is_close(ch) {
            if let Some(k) = stack
                .iter()
                .rposition(|&(open_ch, _, _)| matching_of(open_ch) == Some(ch))
            {
                for &(_, pos, ln) in &stack[k + 1..] {
                    unmatched.push((pos, ln));
                }
                stack.truncate(k);
            } else {
                unmatched.push((i, line));
            }
        }
    }

    for (_, pos, ln) in stack {
        unmatched.push((pos, ln));
    }

    unmatched.sort_by_key(|&(pos, _)| pos);
    let first_unmatched_line = unmatched.first().map(|&(_, ln)| ln);
    let unmatched_positions = unmatched.into_iter().map(|(pos, _)| pos).collect();

    BracketScan {
        unmatched_positions,
        first_unmatched_line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        to_richedit_units(&s.encode_utf16().collect::<Vec<u16>>())
    }

    #[test]
    fn matches_nested_brackets() {
        let units = u("fn main() { let x = [1, (2 + 3)]; }");
        assert_eq!(
            find_caret_bracket(&units, 8),
            CaretBracket::Matched { open: 7, close: 8 }
        );
        assert_eq!(
            find_caret_bracket(&units, 10),
            CaretBracket::Matched { open: 10, close: 34 }
        );
        assert_eq!(
            find_caret_bracket(&units, 21),
            CaretBracket::Matched { open: 20, close: 31 }
        );
    }

    #[test]
    fn detects_unmatched_caret_bracket() {
        let units = u("fn main() { let x = (1 + 2; }");
        assert_eq!(
            find_caret_bracket(&units, 21),
            CaretBracket::Unmatched { pos: 20 }
        );
    }

    #[test]
    fn scans_all_unclosed_brackets_with_line_numbers() {
        let units = u("fn a() {\r\n    let v = [1, 2;\r\n}");
        let scan = scan_unmatched_brackets(&units);
        assert_eq!(scan.unmatched_positions, vec![21]);
        assert_eq!(scan.first_unmatched_line, Some(2));
    }

    #[test]
    fn balanced_document_reports_ok() {
        let units = u("fn ok() {\r\n    let a = [1, (2)];\r\n}");
        let scan = scan_unmatched_brackets(&units);
        assert!(scan.unmatched_positions.is_empty());
        assert_eq!(scan.first_unmatched_line, None);
    }
}
