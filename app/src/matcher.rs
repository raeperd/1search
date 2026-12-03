//! Scores typed text against a name, for applications and `onesearch.match`.

use unicode_normalization::UnicodeNormalization;

/// The tier of the best match of `query` in `name`, or at the start of a word of one of the extra `phrases`,
/// ignoring case.
pub fn score(query: &str, name: &str, phrases: &[String]) -> Option<u8> {
    const INITIALS: [char; 19] = [
        'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ',
        'ㅎ',
    ];
    let needle = query.to_lowercase();
    // macOS stores Hangul file names decomposed (NFD); the search text is composed.
    let name: String = name.nfc().collect();
    // A Hangul name is also matched by its initial consonants, as typed on their own (`카카오톡` → `ㅋㅋㅇㅌ`).
    let consonants: String = name
        .chars()
        .map(|letter| match letter {
            '가'..='힣' => INITIALS[(letter as usize - '가' as usize) / 588],
            _ => letter,
        })
        .collect();
    std::iter::once(name.as_str())
        .chain((consonants != name).then_some(consonants.as_str()))
        .filter_map(|spelling| {
            let lower = spelling.to_lowercase();
            if lower == needle {
                return Some(100);
            }
            if lower.starts_with(&needle) {
                return Some(80);
            }
            // A word starts after anything but a letter, a digit or an apostrophe, and at a change to upper case.
            let mut starts = Vec::new();
            let mut previous = ' ';
            for (at, letter) in spelling.char_indices() {
                if !(previous.is_alphanumeric() || matches!(previous, '\'' | '’'))
                    || (previous.is_lowercase() && letter.is_uppercase())
                {
                    starts.push(at);
                }
                previous = letter;
            }
            // The text may run on past the word it starts in: `aird` matches `Toggle AirDrop` at `Air`.
            if starts.iter().any(|&at| spelling[at..].to_lowercase().starts_with(&needle)) {
                Some(60)
            } else if starts
                .iter()
                .filter_map(|&at| spelling[at..].chars().next())
                .filter(|letter| letter.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect::<String>()
                .starts_with(&needle)
            {
                Some(50)
            } else if lower.contains(&needle) {
                Some(40)
            } else {
                let mut wanted = needle.chars().peekable();
                for letter in lower.chars() {
                    if wanted.peek() == Some(&letter) {
                        wanted.next();
                    }
                }
                wanted.peek().is_none().then_some(20)
            }
        })
        .chain(
            phrases
                .iter()
                .any(|phrase| {
                    // The text may start at any word of a phrase and run on: `not dis` matches `do not disturb`.
                    let lower = phrase.to_lowercase();
                    std::iter::successors(Some(lower.trim_start()), |rest| {
                        rest.split_once(char::is_whitespace).map(|(_, tail)| tail.trim_start())
                    })
                    .any(|tail| tail.starts_with(&needle))
                })
                .then_some(55),
        )
        .max()
}
