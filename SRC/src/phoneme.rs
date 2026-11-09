// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! Words to syllables to sounds: a small English letter-to-sound pass, with an
//! exception list for the words a bench's lyrics actually use, numbers read
//! digit by digit (a model number is not a quantity), and capitals spelled out.
//! A singer needs one vowel per note and a fair guess at the consonants.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ph {
    AA, AE, AH, AO, EH, ER, IH, IY, UH, UW, OW, AY, EY, AW, OY,
    M, N, NG, L, R, W, Y, HH, F, V, TH, DH, S, Z, SH, ZH, P, B, T, D, K, G,
}
use Ph::*;

impl Ph {
    pub fn is_vowel(self) -> bool {
        matches!(self, AA | AE | AH | AO | EH | ER | IH | IY | UH | UW | OW | AY | EY | AW | OY)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Syllable {
    pub onset: Vec<Ph>,
    pub nucleus: Ph,
    pub coda: Vec<Ph>,
    /// The word's spelling, on its first syllable (shown under the melody).
    pub word: Option<String>,
    /// The letters a sing-along line shows for this syllable. Every syllable of
    /// a word together spell it, so the line reads as the words.
    pub text: String,
}

fn exception(word: &str) -> Option<&'static [Ph]> {
    Some(match word {
        "a" => &[AH],
        "the" => &[DH, AH],
        "is" => &[IH, Z],
        "was" => &[W, AH, Z],
        "are" => &[AA, R],
        "has" => &[HH, AE, Z],
        "have" => &[HH, AE, V],
        "had" => &[HH, AE, D],
        "gone" => &[G, AO, N],
        "fine" => &[F, AY, N],
        "again" => &[AH, G, EH, N],
        "one" => &[W, AH, N],
        "two" => &[T, UW],
        "three" => &[TH, R, IY],
        "four" => &[F, AO, R],
        "five" => &[F, AY, V],
        "six" => &[S, IH, K, S],
        "seven" => &[S, EH, V, AH, N],
        "eight" => &[EY, T],
        "nine" => &[N, AY, N],
        "ten" => &[T, EH, N],
        "zero" => &[Z, IY, R, OW],
        "more" => &[M, AO, R],
        "and" => &[AE, N, D],
        "of" => &[AH, V],
        "to" => &[T, UW],
        "on" => &[AO, N],
        "off" => &[AO, F],
        "all" => &[AO, L],
        "well" => &[W, EH, L],
        "you" => &[Y, UW],
        "your" => &[Y, AO, R],
        "they" => &[DH, EY],
        "there" => &[DH, EH, R],
        "today" => &[T, UW, D, EY],
        "bench" => &[B, EH, N, SH],
        "quiet" => &[K, W, AY, AH, T],
        "failed" => &[F, EY, L, D],
        "fail" | "fails" => &[F, EY, L],
        "failure" => &[F, EY, L, Y, ER],
        "fault" | "faults" => &[F, AO, L, T],
        "warning" | "warnings" => &[W, AO, R, N, IH, NG],
        "refused" => &[R, IH, F, Y, UW, Z, D],
        "command" => &[K, AH, M, AE, N, D],
        "timed" => &[T, AY, M, D],
        "out" => &[AW, T],
        "running" => &[R, AH, N, IH, NG],
        "slow" => &[S, L, OW],
        "came" => &[K, EY, M],
        "back" => &[B, AE, K],
        "away" => &[AH, W, EY],
        "went" => &[W, EH, N, T],
        "self" => &[S, EH, L, F],
        "test" | "tests" => &[T, EH, S, T],
        "passed" => &[P, AE, S, T],
        "plugin" | "plugins" => &[P, L, AH, G, IH, N],
        "device" | "devices" => &[D, IH, V, AY, S],
        "recoveries" | "recovered" => &[R, IH, K, AH, V, ER, D],
        "oscilloscope" => &[AA, S, IH, L, AH, S, K, OW, P],
        "generator" => &[D, ZH, EH, N, ER, EY, T, ER],
        "multimeter" => &[M, AH, L, T, IH, M, IY, T, ER],
        "power" => &[P, AW, ER],
        "load" => &[L, OW, D],
        "router" => &[R, AW, T, ER],
        "bus" => &[B, AH, S],
        "song" => &[S, AO, NG],
        "sing" | "sings" => &[S, IH, NG],
        "unresponsive" => &[AH, N, R, IH, S, P, AA, N, S, IH, V],
        "offline" => &[AO, F, L, AY, N],
        "online" => &[AO, N, L, AY, N],
        "hello" => &[HH, EH, L, OW],
        "world" => &[W, ER, L, D],
        "problem" | "problems" => &[P, R, AA, B, L, AH, M],
        "connected" => &[K, AH, N, EH, K, T, IH, D],
        "connection" | "connections" => &[K, AH, N, EH, K, SH, AH, N],
        "error" | "errors" => &[EH, R, ER],
        "window" | "windows" => &[W, IH, N, D, OW],
        "says" => &[S, EH, Z],
        "shows" => &[SH, OW, Z],
        "reads" => &[R, IY, D, Z],
        "point" => &[P, OY, N, T],
        "minus" => &[M, AY, N, AH, S],
        "volts" => &[V, OW, L, T, S],
        "voltage" => &[V, OW, L, T, IH, D, ZH],
        "amps" => &[AE, M, P, S],
        "current" => &[K, ER, AH, N, T],
        "watts" => &[W, AA, T, S],
        "ohms" => &[OW, M, Z],
        "hertz" => &[HH, ER, T, S],
        "rising" => &[R, AY, Z, IH, NG],
        "falling" => &[F, AO, L, IH, NG],
        "milli" => &[M, IH, L, IY],
        "micro" => &[M, AY, K, R, OW],
        "nano" => &[N, AE, N, OW],
        "kilo" => &[K, IH, L, OW],
        "mega" => &[M, EH, G, AH],
        "day" => &[D, EY],
        "good" => &[G, UH, D],
        "night" => &[N, AY, T],
        "every" => &[EH, V, R, IY],
        "thing" | "things" => &[TH, IH, NG],
        "happened" => &[HH, AE, P, AH, N, D],
        "nothing" => &[N, AH, TH, IH, NG],
        "most" => &[M, OW, S, T],
        "this" => &[DH, IH, S],
        "that" => &[DH, AE, T],
        "with" => &[W, IH, TH],
        "from" => &[F, R, AH, M],
        _ => return None,
    })
}
// English `j` is written everywhere below as D then ZH: a stop, then the voiced fricative.

fn letter_name(c: char) -> &'static [Ph] {
    match c {
        'a' => &[EY], 'b' => &[B, IY], 'c' => &[S, IY], 'd' => &[D, IY], 'e' => &[IY], 'f' => &[EH, F],
        'g' => &[D, ZH, IY], 'h' => &[EY, T, SH], 'i' => &[AY], 'j' => &[D, ZH, EY], 'k' => &[K, EY],
        'l' => &[EH, L], 'm' => &[EH, M], 'n' => &[EH, N], 'o' => &[OW], 'p' => &[P, IY],
        'q' => &[K, Y, UW], 'r' => &[AA, R], 's' => &[EH, S], 't' => &[T, IY], 'u' => &[Y, UW],
        'v' => &[V, IY], 'w' => &[D, AH, B, AH, L, Y, UW], 'x' => &[EH, K, S], 'y' => &[W, AY], 'z' => &[Z, IY],
        _ => &[],
    }
}

fn digit_word(c: char) -> &'static [Ph] {
    match c {
        '0' => &[OW],
        '1' => &[W, AH, N],
        '2' => &[T, UW],
        '3' => &[TH, R, IY],
        '4' => &[F, AO, R],
        '5' => &[F, AY, V],
        '6' => &[S, IH, K, S],
        '7' => &[S, EH, V, AH, N],
        '8' => &[EY, T],
        '9' => &[N, AY, N],
        _ => &[],
    }
}

/// Letters to sounds, longest pattern first; `e` at the end of a word lengthens
/// the vowel before it and is not sounded.
fn rules(word: &str) -> Vec<Ph> {
    let w: Vec<char> = word.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let is_v = |c: char| "aeiouy".contains(c);
    // A silent final e: "tone" → long o, "line" → long i.
    let magic = w.len() >= 3 && w[w.len() - 1] == 'e' && !is_v(w[w.len() - 2]) && is_v(w[w.len() - 3]);
    let long_at = if magic { w.len() - 3 } else { usize::MAX };
    let n = w.len();
    while i < n {
        let rest: String = w[i..].iter().collect();
        let two = |p: &str| rest.starts_with(p);
        let (ph, adv): (&[Ph], usize) = if two("tion") { (&[SH, AH, N], 4) }
            else if two("ing") && i + 3 == n { (&[IH, NG], 3) }
            else if two("ed") && i + 2 == n && i > 0 { (&[D], 2) }
            else if two("es") && i + 2 == n && i > 1 { (&[Z], 2) }
            else if two("igh") { (&[AY], 3) }
            else if two("sch") { (&[S, K], 3) }
            else if two("ch") { (&[T, SH], 2) }
            else if two("sh") { (&[SH], 2) }
            else if two("th") { (&[TH], 2) }
            else if two("ph") { (&[F], 2) }
            else if two("wh") { (&[W], 2) }
            else if two("ck") { (&[K], 2) }
            else if two("ng") { (&[NG], 2) }
            else if two("qu") { (&[K, W], 2) }
            else if two("ee") || two("ea") { (&[IY], 2) }
            else if two("oo") { (&[UW], 2) }
            else if two("ou") || two("ow") { (&[AW], 2) }
            else if two("oa") { (&[OW], 2) }
            else if two("oi") || two("oy") { (&[OY], 2) }
            else if two("ai") || two("ay") { (&[EY], 2) }
            else if two("au") || two("aw") { (&[AO], 2) }
            else if two("ar") { (&[AA, R], 2) }
            else if two("er") || two("ir") || two("ur") { (&[ER], 2) }
            else if two("or") { (&[AO, R], 2) }
            else {
                let soft = w.get(i + 1).is_some_and(|c| "eiy".contains(*c));
                let single: &[Ph] = match w[i] {
                    'a' => if i == long_at { &[EY] } else { &[AE] },
                    'e' => if i == n - 1 && n > 2 { &[] } else { &[EH] },
                    'i' => if i == long_at { &[AY] } else { &[IH] },
                    'o' => if i == long_at { &[OW] } else { &[AA] },
                    'u' => if i == long_at { &[UW] } else { &[AH] },
                    'y' => if i == 0 { &[Y] } else if i == n - 1 { &[IY] } else { &[IH] },
                    'b' => &[B],
                    'c' => if soft { &[S] } else { &[K] },
                    'd' => &[D],
                    'f' => &[F],
                    'g' => if soft { &[D, ZH] } else { &[G] },
                    'h' => &[HH],
                    'j' => &[D, ZH],
                    'k' => &[K],
                    'l' => &[L],
                    'm' => &[M],
                    'n' => &[N],
                    'p' => &[P],
                    'q' => &[K],
                    'r' => &[R],
                    's' => &[S],
                    't' => &[T],
                    'v' => &[V],
                    'w' => &[W],
                    'x' => &[K, S],
                    'z' => &[Z],
                    _ => &[],
                };
                (single, 1)
            };
        // A doubled consonant sounds once.
        if !out.is_empty() && ph.len() == 1 && out.last() == ph.first() && !ph[0].is_vowel() {
            i += adv;
            continue;
        }
        out.extend_from_slice(ph);
        i += adv;
    }
    if !out.iter().any(|p| p.is_vowel()) {
        out.insert(out.len().min(1), AH);
    }
    out
}

/// What one token is sung as.
fn sounds(token: &str) -> Vec<Vec<Ph>> {
    let lower = token.to_ascii_lowercase();
    if let Some(e) = exception(&lower) {
        return vec![e.to_vec()];
    }
    // Spell or read a token per kind of run: `34401A` is digits then a letter.
    let has_digit = token.chars().any(|c| c.is_ascii_digit());
    let letters: Vec<char> = token.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    let all_caps = letters.len() >= 2 && letters.len() <= 5 && letters.iter().all(|c| c.is_ascii_uppercase());
    if has_digit || all_caps {
        return token
            .chars()
            .map(|c| {
                if c.is_ascii_digit() { digit_word(c).to_vec() } else { letter_name(c.to_ascii_lowercase()).to_vec() }
            })
            .filter(|p| !p.is_empty())
            .collect();
    }
    if lower.len() == 1 {
        return vec![letter_name(lower.chars().next().unwrap_or(' ')).to_vec()];
    }
    vec![rules(&lower)]
}

/// One word's sounds, cut at its vowels: a vowel is a syllable, and of the
/// consonants between two vowels the last opens the next (more when they are a
/// legal English cluster).
fn syllabify(sounds: &[Ph]) -> Vec<Syllable> {
    let vowels: Vec<usize> = sounds.iter().enumerate().filter(|(_, p)| p.is_vowel()).map(|(i, _)| i).collect();
    let mut out = Vec::new();
    let mut start = 0;
    for (n, &v) in vowels.iter().enumerate() {
        let end = match vowels.get(n + 1) {
            Some(&next) => {
                let between = next - v - 1;
                let take = if between >= 2 && matches!((sounds[next - 2], sounds[next - 1]), (S, T) | (S, P) | (S, K) | (P, L) | (P, R) | (K, L) | (K, R) | (T, R) | (D, R) | (B, L) | (B, R) | (F, L) | (F, R) | (G, L) | (G, R)) { 2 } else { between.min(1) };
                next - take
            }
            None => sounds.len(),
        };
        out.push(Syllable { onset: sounds[start..v].to_vec(), nucleus: sounds[v], coda: sounds[v + 1..end].to_vec(), word: None, text: String::new() });
        start = end;
    }
    out
}

/// A word's spelling cut into `n` pieces for a sing-along line: before the
/// consonant that opens each vowel group when the word has that many, else evenly.
/// A hyphen is not added: the ball says where the syllables are.
pub fn spell_pieces(word: &str, n: usize) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    if n <= 1 || chars.len() <= 1 {
        let mut out = vec![word.to_string()];
        out.resize(n.max(1), String::new());
        return out;
    }
    let is_vowel = |c: char| "aeiouyAEIOUY".contains(c);
    let mut groups = Vec::new();
    for i in 0..chars.len() {
        if is_vowel(chars[i]) && (i == 0 || !is_vowel(chars[i - 1])) {
            groups.push(i);
        }
    }
    // A silent final e is not a group of its own.
    if groups.len() > 1 && groups.last() == Some(&(chars.len() - 1)) && matches!(chars[chars.len() - 1], 'e' | 'E') {
        groups.pop();
    }
    let cuts: Vec<usize> = if groups.len() == n {
        groups.iter().skip(1).map(|g| if *g >= 2 && !is_vowel(chars[g - 1]) { g - 1 } else { *g }).collect()
    } else {
        (1..n).map(|k| (k * chars.len() / n).max(1)).collect()
    };
    let mut out = Vec::with_capacity(n);
    let mut from = 0;
    for cut in cuts.into_iter().chain(std::iter::once(chars.len())) {
        let cut = cut.clamp(from, chars.len());
        out.push(chars[from..cut].iter().collect());
        from = cut;
    }
    out
}

/// The lyric as the syllables a melody sets, one note each.
pub fn syllables(text: &str, max_words: usize) -> Vec<Syllable> {
    let mut out = Vec::new();
    for token in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '\'')).filter(|t| !t.is_empty()).take(max_words) {
        let clean: String = token.chars().filter(|c| *c != '\'').collect();
        let first = out.len();
        for part in sounds(&clean) {
            out.extend(syllabify(&part));
        }
        if let Some(s) = out.get_mut(first) {
            s.word = Some(token.to_string());
        }
        let count = out.len() - first;
        for (s, piece) in out[first..].iter_mut().zip(spell_pieces(token, count)) {
            s.text = piece;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(t: &str) -> usize {
        syllables(t, 50).len()
    }

    #[test]
    fn every_syllable_has_one_vowel_and_every_word_at_least_one_syllable() {
        for s in syllables("the rhythm of strength failed 34401A DMM xyz gpib", 50) {
            assert!(s.nucleus.is_vowel());
            assert!(s.onset.iter().chain(&s.coda).all(|p| !p.is_vowel()));
        }
        assert_eq!(count("hmm"), 1);
    }

    #[test]
    fn exceptions_count_the_way_a_person_sings_them() {
        assert_eq!(count("the oscilloscope failed"), 1 + 4 + 1);
        assert_eq!(count("today"), 2);
    }

    #[test]
    fn a_model_number_is_read_digit_by_digit() {
        // three four four oh one, then the letter A.
        assert_eq!(count("34401A"), 6);
        assert_eq!(syllables("34401A", 5)[3].nucleus, OW);
    }

    #[test]
    fn capitals_are_spelled_and_the_silent_e_is_silent() {
        assert_eq!(count("DMM"), 3);
        let line = syllables("line", 5);
        assert_eq!(line.len(), 1);
        assert_eq!(line[0].nucleus, AY);
    }

    #[test]
    fn nothing_in_the_words_panics_or_sings_punctuation() {
        assert_eq!(count("--- !!! ???"), 0);
        assert_eq!(count("é ñ 日本語"), 0);
        assert!(count("don't stop") >= 2);
    }

    #[test]
    fn a_word_is_cut_where_it_is_sung_and_the_pieces_spell_it_back() {
        assert_eq!(spell_pieces("hello", 2), ["hel", "lo"]);
        assert_eq!(spell_pieces("connection", 3), ["con", "nec", "tion"]);
        assert_eq!(spell_pieces("line", 1), ["line"]);
        assert_eq!(spell_pieces("34401A", 6), ["3", "4", "4", "0", "1", "A"]);
        for (word, n) in [("oscilloscope", 4), ("rhythm", 3), ("a", 3), ("hmm", 2), ("é日本", 2)] {
            let pieces = spell_pieces(word, n);
            assert_eq!(pieces.len(), n, "{word}");
            assert_eq!(pieces.concat(), word);
        }
    }

    #[test]
    fn every_syllable_carries_its_letters_and_the_line_reads_as_the_words() {
        let line: String = syllables("the oscilloscope failed", 50).iter().map(|s| format!("{}{}", if s.word.is_some() { " " } else { "" }, s.text)).collect();
        assert_eq!(line.trim(), "the oscilloscope failed");
    }

    #[test]
    fn the_word_limit_holds() {
        assert_eq!(syllables("one two three four five", 2).len(), 2);
    }
}
