//! Scores typed text against a name on the scale in `docs/features/ranking.md`, for applications and `onesearch.match`.

/// The tier of the best match of `query` in `name`, or at the start of one of the extra `words`, ignoring case.
pub fn score(query: &str, name: &str, words: &[String]) -> Option<u8> {
    let needle = query.to_lowercase();
    let tier = |name: &String| {
        let lower = name.to_lowercase();
        // A word starts after anything that is not a letter or digit, and at a case change (`QuickTime`).
        let mut parts = vec![String::new()];
        let mut previous_lower = false;
        for letter in name.chars() {
            if !letter.is_alphanumeric() || (previous_lower && letter.is_uppercase()) {
                parts.push(String::new());
            }
            if letter.is_alphanumeric() {
                parts.last_mut().unwrap().extend(letter.to_lowercase());
            }
            previous_lower = letter.is_lowercase();
        }
        let initials: String = parts.iter().filter_map(|part| part.chars().next()).collect();
        if lower == needle {
            Some(100)
        } else if lower.starts_with(&needle) {
            Some(80)
        } else if parts.iter().any(|part| part.starts_with(&needle)) {
            Some(60)
        } else if initials.starts_with(&needle) {
            Some(50)
        } else if lower.contains(&needle) {
            Some(40)
        } else {
            None
        }
    };
    let extra = words.iter().any(|word| word.to_lowercase().starts_with(&needle)).then_some(55);
    spellings(name).iter().filter_map(tier).chain(extra).max()
}

/// Whether the letters of `query` are all in `name`, in order: the last tier, which only applications use.
pub fn has_letters_in_order(query: &str, name: &str) -> bool {
    let needle = query.to_lowercase();
    spellings(name).iter().any(|name| {
        let mut wanted = needle.chars().peekable();
        for letter in name.to_lowercase().chars() {
            if wanted.peek() == Some(&letter) {
                wanted.next();
            }
        }
        wanted.peek().is_none()
    })
}

/// The name, and for a Hangul name also its initial consonants as typed on their own (`카카오톡` → `ㅋㅋㅇㅌ`).
fn spellings(name: &str) -> Vec<String> {
    const INITIALS: [char; 19] = [
        'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ',
        'ㅎ',
    ];
    let initials: String = name
        .chars()
        .map(|letter| match letter {
            '가'..='힣' => INITIALS[(letter as usize - '가' as usize) / 588],
            _ => letter,
        })
        .collect();
    let mut spellings = vec![name.to_string()];
    if initials != name {
        spellings.push(initials);
    }
    spellings
}
