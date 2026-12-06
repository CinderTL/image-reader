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
}
