use std::cmp::Ordering;

/// Natural order: digit runs compare by numeric value, text compares
/// case-insensitively. "2" < "10", "002" < "010".
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (ac, bc): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (mut i, mut j) = (0, 0);
    while i < ac.len() && j < bc.len() {
        if ac[i].is_ascii_digit() && bc[j].is_ascii_digit() {
            let si = i;
            while i < ac.len() && ac[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < bc.len() && bc[j].is_ascii_digit() {
                j += 1;
            }
            let na: String = ac[si..i].iter().skip_while(|c| **c == '0').collect();
            let nb: String = bc[sj..j].iter().skip_while(|c| **c == '0').collect();
            let ord = na.len().cmp(&nb.len()).then_with(|| na.cmp(&nb));
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            let ord = ac[i].to_lowercase().cmp(bc[j].to_lowercase());
            if ord != Ordering::Equal {
                return ord;
            }
            i += 1;
            j += 1;
        }
    }
    (ac.len() - i).cmp(&(bc.len() - j)).then_with(|| a.cmp(b))
}

/// Chapter order: compare the numbers in each name, in sequence, so
/// "c1", "Chapter 2", "Case 3", "Ch.10", "Ch.10.5" sort by number whatever
/// the prefix. Names without numbers come first. Ties fall back to
/// `natural_cmp`.
pub fn chapter_cmp(a: &str, b: &str) -> Ordering {
    let (na, nb) = (numbers(a), numbers(b));
    let by_numbers = match (na.is_empty(), nb.is_empty()) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => na
            .iter()
            .map(|n| (n.len(), n))
            .cmp(nb.iter().map(|n| (n.len(), n))),
    };
    by_numbers.then_with(|| natural_cmp(a, b))
}

/// Digit runs in `s`, leading zeros stripped ("0" stays "0").
fn numbers(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|run| !run.is_empty())
        .map(|run| {
            let t = run.trim_start_matches('0');
            if t.is_empty() {
                "0".to_string()
            } else {
                t.to_string()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut v: Vec<&str>) -> Vec<&str> {
        v.sort_by(|a, b| natural_cmp(a, b));
        v
    }

    #[test]
    fn plain_numbers_sort_numerically() {
        assert_eq!(sorted(vec!["10", "2", "1"]), vec!["1", "2", "10"]);
    }

    #[test]
    fn zero_padded_numbers_sort_numerically() {
        assert_eq!(sorted(vec!["010", "002", "001"]), vec!["001", "002", "010"]);
    }

    #[test]
    fn text_is_case_insensitive() {
        assert_eq!(
            sorted(vec!["page10.png", "Page2.jpg"]),
            vec!["Page2.jpg", "page10.png"]
        );
    }

    #[test]
    fn mixed_padding_is_stable() {
        assert_eq!(
            sorted(vec!["02", "1", "10", "003"]),
            vec!["1", "02", "003", "10"]
        );
    }

    fn chapters(mut v: Vec<&str>) -> Vec<&str> {
        v.sort_by(|a, b| chapter_cmp(a, b));
        v
    }

    #[test]
    fn chapters_sort_by_number_whatever_the_prefix() {
        assert_eq!(
            chapters(vec!["Ch.10", "Chapter 2", "c1", "Case 3", "Book 4"]),
            vec!["c1", "Chapter 2", "Case 3", "Book 4", "Ch.10"]
        );
    }

    #[test]
    fn decimal_chapters_sit_between_whole_ones() {
        assert_eq!(
            chapters(vec!["Ch.11", "Ch.10.5", "Ch.010"]),
            vec!["Ch.010", "Ch.10.5", "Ch.11"]
        );
    }

    #[test]
    fn names_without_numbers_come_first() {
        assert_eq!(
            chapters(vec!["Ch 1", "Prologue", "Ch 2"]),
            vec!["Prologue", "Ch 1", "Ch 2"]
        );
    }

    #[test]
    fn volume_then_chapter_numbers() {
        assert_eq!(
            chapters(vec!["Vol 2 Ch 1", "Vol 1 Ch 12", "Vol 1 Ch 3"]),
            vec!["Vol 1 Ch 3", "Vol 1 Ch 12", "Vol 2 Ch 1"]
        );
    }
}
