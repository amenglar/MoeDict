//! Dependency-free English lemmatisation helpers.
//!
//! The dictionary itself is the source of truth: this module only proposes
//! candidate base forms (irregular table first, then regular suffix rules) so
//! callers can probe the index for exact matches.

use std::collections::HashSet;

/// Return candidate lemmas for an ASCII English word in priority order.
///
/// The exact lower-cased input is never returned. Non-ASCII or non-alphabetic
/// input (other than hyphens) yields an empty list.
pub fn lemmatize_candidates(word: &str) -> Vec<String> {
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if !trimmed
        .bytes()
        .all(|byte| byte.is_ascii_alphabetic() || byte == b'-')
    {
        return Vec::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.contains('-') {
        return lemmatize_word(&lower);
    }

    let parts: Vec<&str> = lower.split('-').collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Vec::new();
    }
    let mut results = vec![String::new()];
    for part in parts {
        let mut alternatives = lemmatize_word(part);
        if alternatives.is_empty() {
            alternatives.push(part.to_string());
        }
        let mut next = Vec::new();
        for prefix in &results {
            for alt in &alternatives {
                let joined = if prefix.is_empty() {
                    alt.clone()
                } else {
                    format!("{prefix}-{alt}")
                };
                next.push(joined);
                if next.len() >= 32 {
                    break;
                }
            }
            if next.len() >= 32 {
                break;
            }
        }
        results = next;
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for candidate in results {
        if candidate != lower && seen.insert(candidate.clone()) {
            out.push(candidate);
        }
    }
    out
}

fn lemmatize_word(lower: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |candidate: &str| {
        if !candidate.is_empty() && candidate != lower && seen.insert(candidate.to_string()) {
            out.push(candidate.to_string());
        }
    };

    for lemma in irregular_forms(lower) {
        push(lemma);
    }

    let len = lower.len();

    // -ies -> -y
    if len > 3 && lower.ends_with("ies") {
        push(&format!("{}y", &lower[..len - 3]));
    }

    // -ves -> -f / -fe
    if len > 3 && lower.ends_with("ves") {
        let stem = &lower[..len - 3];
        push(&format!("{stem}f"));
        push(&format!("{stem}fe"));
    }

    // -es -> strip -es and strip -s
    if len > 3 && lower.ends_with("es") {
        push(&lower[..len - 2]);
        push(&lower[..len - 1]);
    }

    // -s (but not -ss)
    if len > 3 && lower.ends_with('s') && !lower.ends_with("ss") {
        push(&lower[..len - 1]);
    }

    // -ied -> -y
    if len > 3 && lower.ends_with("ied") {
        push(&format!("{}y", &lower[..len - 3]));
    }

    // -ed -> strip -ed, strip -d, and collapse doubled consonants
    if len > 3 && lower.ends_with("ed") {
        let stem = &lower[..len - 2];
        push(stem);
        push(&lower[..len - 1]);
        if let Some(single) = undouble(stem) {
            push(single);
        }
    }

    // -ing -> strip -ing, -ying -> -ie, +e, and collapse doubled consonants
    if len > 4 && lower.ends_with("ing") {
        let stem = &lower[..len - 3];
        push(stem);
        if lower.ends_with("ying") {
            push(&format!("{}ie", &lower[..len - 4]));
        }
        push(&format!("{stem}e"));
        if let Some(single) = undouble(stem) {
            push(single);
        }
    }

    // -iest / -ier -> -y
    if len > 5 && lower.ends_with("iest") {
        push(&format!("{}y", &lower[..len - 4]));
    }
    if len > 4 && lower.ends_with("ier") {
        push(&format!("{}y", &lower[..len - 3]));
    }

    // -est / -er -> strip, strip final consonant, collapse doubled consonants
    if len > 4 && lower.ends_with("est") {
        let stem = &lower[..len - 3];
        push(stem);
        push(&lower[..len - 2]);
        if let Some(single) = undouble(stem) {
            push(single);
        }
    }
    if len > 3 && lower.ends_with("er") {
        let stem = &lower[..len - 2];
        push(stem);
        push(&lower[..len - 1]);
        if let Some(single) = undouble(stem) {
            push(single);
        }
    }

    out
}

/// If `stem` ends with the same consonant twice, return it with one removed.
fn undouble(stem: &str) -> Option<&str> {
    let bytes = stem.as_bytes();
    let len = bytes.len();
    if len < 2 {
        return None;
    }
    let last = bytes[len - 1];
    let previous = bytes[len - 2];
    if last == previous && last.is_ascii_alphabetic() && !is_vowel(last) {
        Some(&stem[..len - 1])
    } else {
        None
    }
}

fn is_vowel(byte: u8) -> bool {
    matches!(byte, b'a' | b'e' | b'i' | b'o' | b'u')
}

fn irregular_forms(word: &str) -> &'static [&'static str] {
    match word {
        // Irregular verbs
        "am" | "is" | "are" | "was" | "were" | "been" => &["be"],
        "went" | "gone" | "goes" => &["go"],
        "has" | "had" => &["have"],
        "does" | "did" | "done" => &["do"],
        "said" | "says" => &["say"],
        "made" => &["make"],
        "took" | "taken" => &["take"],
        "came" => &["come"],
        "saw" | "seen" => &["see"],
        "knew" | "known" => &["know"],
        "got" | "gotten" => &["get"],
        "gave" | "given" => &["give"],
        "found" => &["find"],
        "thought" => &["think"],
        "told" => &["tell"],
        "became" => &["become"],
        "left" => &["leave"],
        "felt" => &["feel"],
        "brought" => &["bring"],
        "began" | "begun" => &["begin"],
        "kept" => &["keep"],
        "held" => &["hold"],
        "wrote" | "written" => &["write"],
        "stood" => &["stand"],
        "heard" => &["hear"],
        "meant" => &["mean"],
        "met" => &["meet"],
        "ran" => &["run"],
        "paid" => &["pay"],
        "sat" => &["sit"],
        "spoke" | "spoken" => &["speak"],
        "lay" | "lain" | "lying" => &["lie"],
        "led" => &["lead"],
        "grew" | "grown" => &["grow"],
        "lost" => &["lose"],
        "fell" | "fallen" => &["fall"],
        "sent" => &["send"],
        "built" => &["build"],
        "understood" => &["understand"],
        "drew" | "drawn" => &["draw"],
        "broke" | "broken" => &["break"],
        "spent" => &["spend"],
        "rose" | "risen" => &["rise"],
        "drove" | "driven" => &["drive"],
        "bought" => &["buy"],
        "wore" | "worn" => &["wear"],
        "chose" | "chosen" => &["choose"],
        "sought" => &["seek"],
        "threw" | "thrown" => &["throw"],
        "caught" => &["catch"],
        "dealt" => &["deal"],
        "won" => &["win"],
        "forgot" | "forgotten" => &["forget"],
        "taught" => &["teach"],
        "ate" | "eaten" => &["eat"],
        "sang" | "sung" => &["sing"],
        "drank" | "drunk" => &["drink"],
        "swam" | "swum" => &["swim"],
        "flew" | "flown" => &["fly"],
        "rode" | "ridden" => &["ride"],
        "slept" => &["sleep"],
        "fed" => &["feed"],
        "stuck" => &["stick"],
        "hung" => &["hang"],
        "shot" => &["shoot"],
        "rang" | "rung" => &["ring"],
        "sank" | "sunk" => &["sink"],
        "blew" | "blown" => &["blow"],
        "stole" | "stolen" => &["steal"],
        "froze" | "frozen" => &["freeze"],
        "woke" | "woken" => &["wake"],
        "tore" | "torn" => &["tear"],
        "hid" | "hidden" => &["hide"],
        "shone" => &["shine"],
        "swore" | "sworn" => &["swear"],
        "swept" => &["sweep"],
        "wept" => &["weep"],
        "crept" => &["creep"],
        "slid" => &["slide"],
        "bent" => &["bend"],
        "lent" => &["lend"],
        "lit" => &["light"],
        "fled" => &["flee"],
        "fought" => &["fight"],
        "bit" | "bitten" => &["bite"],
        "shook" | "shaken" => &["shake"],
        "forgave" | "forgiven" => &["forgive"],
        "forbade" | "forbidden" => &["forbid"],
        "arose" | "arisen" => &["arise"],
        "awoke" | "awoken" => &["awake"],
        "bore" | "borne" | "born" => &["bear"],
        "bound" => &["bind"],
        "bled" => &["bleed"],
        "bred" => &["breed"],
        "clung" => &["cling"],
        "dug" => &["dig"],
        "dreamt" => &["dream"],
        "ground" => &["grind"],
        "knelt" => &["kneel"],
        "leant" => &["lean"],
        "leapt" => &["leap"],
        "mistook" | "mistaken" => &["mistake"],
        "overcame" => &["overcome"],
        "proven" => &["prove"],
        "sold" => &["sell"],
        "showed" | "shown" => &["show"],
        "shrank" | "shrunk" => &["shrink"],
        "sown" => &["sow"],
        "spelt" => &["spell"],
        "spilt" => &["spill"],
        "spun" => &["spin"],
        "sprang" | "sprung" => &["spring"],
        "stung" => &["sting"],
        "stank" | "stunk" => &["stink"],
        "struck" => &["strike"],
        "strove" | "striven" => &["strive"],
        "swollen" => &["swell"],
        "trod" | "trodden" => &["tread"],
        "underwent" | "undergone" => &["undergo"],
        "undid" | "undone" => &["undo"],
        "wove" | "woven" => &["weave"],
        "withdrew" | "withdrawn" => &["withdraw"],
        "withheld" => &["withhold"],
        "wound" => &["wind"],
        "swung" => &["swing"],
        "slew" | "slain" => &["slay"],
        "foresaw" | "foreseen" => &["foresee"],

        // Irregular plurals
        "men" => &["man"],
        "women" => &["woman"],
        "children" => &["child"],
        "feet" => &["foot"],
        "teeth" => &["tooth"],
        "geese" => &["goose"],
        "mice" => &["mouse"],
        "lice" => &["louse"],
        "oxen" => &["ox"],
        "people" => &["person"],
        "pence" => &["penny"],
        "dice" => &["die"],
        "leaves" => &["leaf", "leave"],
        "lives" => &["life", "live"],
        "knives" => &["knife"],
        "wives" => &["wife"],
        "wolves" => &["wolf"],
        "shelves" => &["shelf"],
        "halves" => &["half"],
        "calves" => &["calf"],
        "selves" => &["self"],
        "loaves" => &["loaf"],
        "thieves" => &["thief"],
        "scarves" => &["scarf"],
        "elves" => &["elf"],
        "sheaves" => &["sheaf"],
        "hooves" => &["hoof"],
        "dwarves" => &["dwarf"],
        "wharves" => &["wharf"],
        "analyses" => &["analysis"],
        "bases" => &["base", "basis"],
        "crises" => &["crisis"],
        "theses" => &["thesis"],
        "hypotheses" => &["hypothesis"],
        "diagnoses" => &["diagnosis"],
        "oases" => &["oasis"],
        "axes" => &["axe", "axis"],
        "indices" => &["index"],
        "matrices" => &["matrix"],
        "vertices" => &["vertex"],
        "appendices" => &["appendix"],
        "bacteria" => &["bacterium"],
        "data" => &["datum"],
        "media" => &["medium"],
        "criteria" => &["criterion"],
        "phenomena" => &["phenomenon"],
        "genera" => &["genus"],
        "corpora" => &["corpus"],
        "algae" => &["alga"],
        "larvae" => &["larva"],
        "vertebrae" => &["vertebra"],
        "cacti" => &["cactus"],
        "fungi" => &["fungus"],
        "nuclei" => &["nucleus"],
        "radii" => &["radius"],
        "stimuli" => &["stimulus"],
        "syllabi" => &["syllabus"],
        "alumni" => &["alumnus"],
        "foci" => &["focus"],
        "loci" => &["locus"],
        "quizzes" => &["quiz"],

        // Irregular adjectives and adverbs
        "better" | "best" => &["good"],
        "worse" | "worst" => &["bad"],
        "further" | "furthest" | "farther" | "farthest" => &["far"],
        "less" | "least" => &["little"],
        "more" | "most" => &["much"],
        "elder" | "eldest" => &["old"],

        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::lemmatize_candidates;

    fn candidates(word: &str) -> Vec<String> {
        lemmatize_candidates(word)
    }

    #[test]
    fn irregular_verbs_map_to_base() {
        assert_eq!(candidates("went")[0], "go");
        assert_eq!(candidates("gone")[0], "go");
        assert_eq!(candidates("took")[0], "take");
        assert_eq!(candidates("taken")[0], "take");
        assert_eq!(candidates("wrote")[0], "write");
        assert_eq!(candidates("written")[0], "write");
        assert_eq!(candidates("bought")[0], "buy");
        assert_eq!(candidates("thought")[0], "think");
        assert_eq!(candidates("caught")[0], "catch");
        assert_eq!(candidates("taught")[0], "teach");
        assert_eq!(candidates("brought")[0], "bring");
        assert_eq!(candidates("children")[0], "child");
        assert_eq!(candidates("mice")[0], "mouse");
        assert_eq!(candidates("feet")[0], "foot");
        assert_eq!(candidates("teeth")[0], "tooth");
        assert_eq!(candidates("people")[0], "person");
        assert_eq!(candidates("analyses")[0], "analysis");
        assert_eq!(candidates("phenomena")[0], "phenomenon");
        assert_eq!(candidates("criteria")[0], "criterion");
        assert_eq!(candidates("matrices")[0], "matrix");
    }

    #[test]
    fn irregular_adjectives_map_to_base() {
        assert_eq!(candidates("better")[0], "good");
        assert_eq!(candidates("best")[0], "good");
        assert_eq!(candidates("worse")[0], "bad");
        assert_eq!(candidates("worst")[0], "bad");
        assert_eq!(candidates("further")[0], "far");
        assert_eq!(candidates("furthest")[0], "far");
        assert_eq!(candidates("farther")[0], "far");
        assert_eq!(candidates("farthest")[0], "far");
        assert_eq!(candidates("less")[0], "little");
        assert_eq!(candidates("least")[0], "little");
        assert_eq!(candidates("more")[0], "much");
        assert_eq!(candidates("most")[0], "much");
    }

    #[test]
    fn regular_suffix_rules() {
        assert!(candidates("studies").contains(&"study".to_string()));
        assert!(candidates("cities").contains(&"city".to_string()));
        assert!(candidates("studied").contains(&"study".to_string()));
        assert!(candidates("carried").contains(&"carry".to_string()));
        assert!(candidates("boxes").contains(&"box".to_string()));
        assert!(candidates("watches").contains(&"watch".to_string()));
        assert!(candidates("cats").contains(&"cat".to_string()));
        assert!(candidates("stopped").contains(&"stop".to_string()));
        assert!(candidates("liked").contains(&"like".to_string()));
        assert!(candidates("making").contains(&"make".to_string()));
        assert!(candidates("running").contains(&"run".to_string()));
        assert!(candidates("dying").contains(&"die".to_string()));
        assert!(candidates("happier").contains(&"happy".to_string()));
        assert!(candidates("happiest").contains(&"happy".to_string()));
        assert!(candidates("bigger").contains(&"big".to_string()));
        assert!(candidates("biggest").contains(&"big".to_string()));
        assert!(candidates("larger").contains(&"large".to_string()));
        assert!(candidates("largest").contains(&"large".to_string()));
        // -ss is not treated as a plural suffix.
        assert!(!candidates("glass").contains(&"glas".to_string()));
    }

    #[test]
    fn excludes_exact_lowercase_input_and_deduplicates() {
        for word in ["cat", "make", "go", "be", "happy"] {
            assert!(!candidates(word).contains(&word.to_string()));
        }
        let list = candidates("running");
        let mut unique = list.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(list.len(), unique.len());
    }

    #[test]
    fn is_case_insensitive_and_handles_hyphenated_words() {
        assert_eq!(candidates("Went")[0], "go");
        assert!(candidates("studying").contains(&"study".to_string()));
        let hyphenated = candidates("well-known");
        assert!(hyphenated.contains(&"well-know".to_string()));
        assert!(candidates("children-in-law").contains(&"child-in-law".to_string()));
    }

    #[test]
    fn rejects_non_ascii_and_empty_input() {
        assert!(candidates("").is_empty());
        assert!(candidates("   ").is_empty());
        assert!(candidates("香蕉").is_empty());
        assert!(candidates("hello world").is_empty());
        assert!(candidates("123").is_empty());
    }
}
