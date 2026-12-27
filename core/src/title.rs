/// Lower case, with each Thai leading vowel (เ แ โ ใ ไ) moved behind the consonant it is read after.
pub fn sort_key(name: &str) -> String {
    let mut chars: Vec<char> = name.to_lowercase().chars().collect();
    let mut i = 0;
    while i + 1 < chars.len() {
        if ('\u{0E40}'..='\u{0E44}').contains(&chars[i]) {
            chars.swap(i, i + 1);
            i += 1;
        }
        i += 1;
    }
    chars.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thai_sorts_by_consonant_not_by_leading_vowel() {
        let mut names = vec!["ขนม", "เกม", "Zoo", "apple", "คน"];
        names.sort_by_key(|n| sort_key(n));
        assert_eq!(names, ["apple", "Zoo", "เกม", "ขนม", "คน"]);
    }
}
