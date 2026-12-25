//! Noaniq qidiruv: harflar tartib bilan uchrasa mos, so'z boshi va ketma-ketlik ustun.

pub struct Match {
    pub score: i32,
    /// Mos kelgan belgilarning tartib raqami (belgi, bayt emas).
    pub at: Vec<u32>,
}

/// Bo'shliq bilan ajratilgan har bir bo'lak topilishi shart.
pub fn find(query: &str, text: &str) -> Option<Match> {
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = chars.iter().map(|c| fold(*c)).collect();
    let name = chars.iter().rposition(|c| *c == '/').map_or(0, |i| i + 1);
    let mut total = Match { score: 0, at: Vec::new() };
    for word in query.split_whitespace() {
        let word: Vec<char> = word.chars().map(fold).collect();
        // Fayl nomining o'zida topilsa, papka yo'lidagidan muhimroq.
        let in_name = word_match(&word, &chars, &lower, name).map(|m| {
            let whole = m.at.first().is_some_and(|i| boundary(&chars, *i as usize));
            Match { score: m.score + if whole { 40 } else { 0 }, ..m }
        });
        // Lekin nomda sochilib yotgan harflar yo'ldagi butun so'zdan ustun bo'lmaydi.
        let in_path = word_match(&word, &chars, &lower, 0);
        let m = in_name.into_iter().chain(in_path).max_by_key(|m| m.score)?;
        total.score += m.score;
        total.at.extend(m.at);
    }
    total.score -= chars.len() as i32 / 8;
    total.at.sort_unstable();
    total.at.dedup();
    Some(total)
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// So'z boshi: `_`, `/`, `.`dan keyin yoki `camelCase`dagi bosh harf.
fn boundary(chars: &[char], i: usize) -> bool {
    i == 0
        || !chars[i - 1].is_alphanumeric()
        || (chars[i].is_uppercase() && chars[i - 1].is_lowercase())
}

fn word_match(word: &[char], chars: &[char], lower: &[char], from: usize) -> Option<Match> {
    // Oldinga: eng erta tugaydigan moslik. Orqaga: uni eng qisqa holga keltirish.
    let mut wanted = word.iter();
    let mut next = wanted.next();
    let mut end = from;
    while let Some(w) = next {
        end = (end..lower.len()).find(|i| lower[*i] == *w)? + 1;
        next = wanted.next();
    }
    let mut at = Vec::with_capacity(word.len());
    let mut i = end;
    for w in word.iter().rev() {
        i = (from..i).rev().find(|i| lower[*i] == *w)?;
        at.push(i as u32);
    }
    at.reverse();

    let mut score = 0;
    let mut previous = None;
    for &i in &at {
        let i = i as usize;
        score += 10;
        score += if boundary(chars, i) { 12 } else { 0 };
        match previous {
            Some(p) if p + 1 == i => score += 14,
            Some(p) => score -= ((i - p) as i32).min(10),
            None => {}
        }
        previous = Some(i);
    }
    Some(Match { score, at })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn best<'a>(query: &str, items: &[&'a str]) -> &'a str {
        let score = |t: &&&str| find(query, t).map_or(i32::MIN, |m| m.score);
        items.iter().max_by_key(score).unwrap()
    }

    #[test]
    fn prefers_names_boundaries_and_runs() {
        assert_eq!(best("app", &["src/mapped/zap.rs", "src/app.rs", "a/p/p.rs"]), "src/app.rs");
        assert_eq!(best("fb", &["lib/fabric.ts", "lib/foo_bar.ts"]), "lib/foo_bar.ts");
        let paths = ["winapi-0.4/lib/libwinapi_input_l1.lib", "winit-0.30/src/lib.rs"];
        assert_eq!(best("winitlib", &paths), "winit-0.30/src/lib.rs");
        assert_eq!(best("gB", &["bigbox.ts", "getBuffer.ts"]), "getBuffer.ts");
    }

    #[test]
    fn all_words_must_match_in_any_order() {
        assert!(find("rs nvim", "src/nvim/mod.rs").is_some());
        assert!(find("py nvim", "src/nvim/mod.rs").is_none());
        assert_eq!(find("mod", "src/nvim/mod.rs").unwrap().at, [9, 10, 11]);
        assert!(find("", "abc").unwrap().at.is_empty());
        assert!(find("İŞ", "iş/ğ.py").is_some());
    }
}
