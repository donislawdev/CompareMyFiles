//! The nearest correct word for a mistyped one.

/// The word that needs the fewest letters changed, when it needs only a few. Then the only word
/// that starts like this one, so `--header` is enough for `--header-row`.
pub fn closest<'a>(given: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let given: Vec<char> = given.to_lowercase().chars().take(LONGEST).collect();
    let allowed = (given.len() / 3).min(2);
    let mut nearest = None;
    let mut longer = Vec::new();
    for word in known {
        let distance = distance(&given, word);
        if distance <= allowed && nearest.is_none_or(|(least, _)| distance < least) {
            nearest = Some((distance, word));
        }
        if longer.len() < 2 && given.len() > SHORTEST && starts_with(word, &given) {
            longer.push(word);
        }
    }
    let only = if let [word] = longer[..] {
        Some(word)
    } else {
        None
    };
    nearest.map(|(_, word)| word).or(only)
}

/// So few letters start too many words.
const SHORTEST: usize = 2;

/// A longer text is not a typing mistake, and comparing it would take long.
const LONGEST: usize = 100;

fn starts_with(word: &str, given: &[char]) -> bool {
    let mut letters = word.chars().flat_map(char::to_lowercase);
    given.iter().all(|sign| letters.next() == Some(*sign))
}

/// How many letters have to be added, removed, replaced or swapped with their neighbour.
fn distance(given: &[char], word: &str) -> usize {
    let word: Vec<char> = word.to_lowercase().chars().take(LONGEST).collect();
    let mut before = Vec::new();
    let mut last: Vec<usize> = (0..=word.len()).collect();
    for i in 1..=given.len() {
        let mut row = vec![i];
        for j in 1..=word.len() {
            let replaced = last[j - 1] + usize::from(given[i - 1] != word[j - 1]);
            let mut best = replaced.min(last[j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && given[i - 1] == word[j - 2] && given[i - 2] == word[j - 1] {
                best = best.min(before[j - 2] + 1);
            }
            row.push(best);
        }
        before = std::mem::replace(&mut last, row);
    }
    last[word.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_slip_finds_its_word_and_another_word_does_not() {
        let known = ["Price", "Product name", "Id"];
        assert_eq!(closest("prcie", known), Some("Price"));
        assert_eq!(closest("Prce", known), Some("Price"));
        assert_eq!(closest("product  nmae", known), Some("Product name"));
        assert_eq!(closest("prdct nam", known), None);
        assert_eq!(closest("Products nam", known), Some("Product name"));
        assert_eq!(closest("Ix", known), None);
        assert_eq!(closest("", known), None);
        assert_eq!(closest("Prod", known), Some("Product name"));
        assert_eq!(closest("Pr", known), None);
        let two = ["--ignore-case", "--ignore-zeros", "--header-row"];
        assert_eq!(closest("--ignore", two), None);
        assert_eq!(closest("--header", two), Some("--header-row"));
    }
}
