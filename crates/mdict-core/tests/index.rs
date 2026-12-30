use std::fs;

use mdict_core::util::{adler32, hash_id, normalize_resource_path};
use mdict_core::{DictionaryStore, IndexBuilder, IndexFile, Settings};

#[test]
fn adler32_matches_reference() {
    assert_eq!(adler32(b"123456789"), 0x091e01de);
    assert_eq!(adler32(b""), 1);
}

#[test]
fn ids_are_stable_hex() {
    let a = hash_id("/tmp/词典/a.mdx");
    let b = hash_id("/tmp/词典/a.mdx");
    assert_eq!(a, b);
    assert_eq!(a.len(), 64);
    assert!(a.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn resource_paths_are_normalised() {
    assert_eq!(normalize_resource_path("\\Sound\\A.WAV"), "sound/a.wav");
    assert_eq!(
        normalize_resource_path("file:///C:/Images/Pic.png"),
        "c:/images/pic.png"
    );
    assert_eq!(normalize_resource_path("\u{1e}img.png\u{1f}"), "img.png");
    assert_eq!(
        normalize_resource_path("/images/a%20b.png"),
        "images/a b.png"
    );
}

#[test]
fn index_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.idx");
    let mut builder = IndexBuilder::new(dir.path(), 42, 7).unwrap();
    builder.add("apple", b"<b>apple</b>").unwrap();
    builder.add("Apple", b"<b>Apple</b>").unwrap();
    builder.add("apply", b"<i>apply</i>").unwrap();
    builder.add("香蕉", "香蕉".as_bytes()).unwrap();
    builder.add("", b"ignored empty key").unwrap();
    let stats = builder.finish(&path).unwrap();
    assert_eq!(stats.entries, 4);
    assert_eq!(stats.raw_bytes, 12 + 12 + 12 + "香蕉".len() as u64);

    let index = IndexFile::open(&path).unwrap();
    assert_eq!(index.len(), 4);
    assert_eq!(index.source_size(), 42);
    assert_eq!(index.source_mtime(), 7);

    let (key, html) = index.exact("apple").unwrap().unwrap();
    assert_eq!(key, "apple");
    assert!(html.contains("apple"));

    // Case-insensitive fallback still works.
    assert!(index.exact("APPLE").unwrap().is_some());

    let prefix = index.prefix("appl", 10).unwrap();
    assert!(prefix.iter().any(|word| word.eq_ignore_ascii_case("apple")));
    assert!(prefix.iter().any(|word| word == "apply"));

    let chinese = index.prefix("香", 10).unwrap();
    assert!(chinese.contains(&"香蕉".to_string()));

    assert!(index.exact("missing").unwrap().is_none());
    assert!(index.random_key().unwrap().is_some());
    assert!(index.definition(0).is_ok());
}

#[test]
fn index_follows_link_redirects() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("links.idx");
    let mut builder = IndexBuilder::new(dir.path(), 1, 1).unwrap();
    builder.add("Buch", b"<p><b>Buch</b> book</p>").unwrap();
    builder.add("buch", b"@@@LINK=Buch").unwrap();
    builder.add("Buchstabe", b"letter").unwrap();
    builder.add("wrapped", b"<p>@@@LINK=Buchstabe</p>").unwrap();
    builder.add("chained", b"@@@LINK=buch\r\n").unwrap();
    builder.add("loopA", b"@@@LINK=loopB").unwrap();
    builder.add("loopB", b"@@@LINK=loopA").unwrap();
    builder.add("dangling", b"@@@LINK=missing").unwrap();
    builder.finish(&path).unwrap();

    let index = IndexFile::open(&path).unwrap();

    let (key, html) = index.exact("buch").unwrap().unwrap();
    assert_eq!(key, "buch");
    assert!(html.contains("book"));
    assert!(!html.contains("@@@LINK"));

    let (_, html) = index.exact("wrapped").unwrap().unwrap();
    assert_eq!(html, "letter");

    // Redirects are followed transitively, and case fallbacks still apply.
    let (_, html) = index.exact("chained").unwrap().unwrap();
    assert!(html.contains("book"));

    // Cycles terminate and return whatever was resolved last.
    assert!(index.exact("loopA").unwrap().is_some());

    // Dangling targets keep the raw marker rather than dropping the entry.
    let (_, html) = index.exact("dangling").unwrap().unwrap();
    assert!(html.contains("@@@LINK"));
}

#[test]
fn index_handles_duplicate_headwords() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dup.idx");
    let mut builder = IndexBuilder::new(dir.path(), 1, 1).unwrap();
    builder.add("bank", b"financial institution").unwrap();
    builder.add("bank", b"river bank").unwrap();
    builder.add("bank", b"financial institution").unwrap();
    builder.finish(&path).unwrap();

    let index = IndexFile::open(&path).unwrap();
    let (key, html) = index.exact("bank").unwrap().unwrap();
    assert_eq!(key, "bank");
    assert!(!html.is_empty());
    assert_eq!(index.prefix("ban", 10).unwrap(), vec!["bank".to_string()]);
}

#[test]
fn exact_all_returns_homonyms_deduplicates_and_follows_redirects() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("all.idx");
    let mut builder = IndexBuilder::new(dir.path(), 1, 1).unwrap();
    builder.add("bank", b"financial institution").unwrap();
    builder.add("bank", b"river bank").unwrap();
    builder.add("bank", b"financial institution").unwrap();
    builder.add("lender", b"@@@LINK=bank").unwrap();
    builder.finish(&path).unwrap();

    let index = IndexFile::open(&path).unwrap();

    let all = index.exact_all("bank").unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].0, "bank");
    assert_eq!(all[0].1, "financial institution");
    assert_eq!(all[1].1, "river bank");

    let redirect = index.exact_all("lender").unwrap();
    assert_eq!(redirect.len(), 1);
    assert_eq!(redirect[0].0, "lender");
    assert_eq!(redirect[0].1, "financial institution");
}

#[test]
fn adjacent_steps_skips_case_variants_and_stops_at_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("adjacent.idx");
    let mut builder = IndexBuilder::new(dir.path(), 1, 1).unwrap();
    builder.add("alpha", b"a").unwrap();
    builder.add("Alpha", b"A").unwrap();
    builder.add("beta", b"b").unwrap();
    builder.add("gamma", b"g").unwrap();
    builder.finish(&path).unwrap();

    let index = IndexFile::open(&path).unwrap();

    assert_eq!(index.adjacent("alpha", 1).unwrap().as_deref(), Some("beta"));
    assert_eq!(
        index.adjacent("alpha", 2).unwrap().as_deref(),
        Some("gamma")
    );
    assert_eq!(
        index.adjacent("gamma", -1).unwrap().as_deref(),
        Some("beta")
    );
    assert_eq!(
        index.adjacent("gamma", -2).unwrap().as_deref(),
        Some("alpha")
    );
    assert!(index.adjacent("alpha", -1).unwrap().is_none());
    assert!(index.adjacent("gamma", 1).unwrap().is_none());
    assert!(index.adjacent("beta", 0).unwrap().is_none());
}

#[test]
fn fuzzy_matches_transposition_omission_and_ignores_case() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fuzzy.idx");
    let mut builder = IndexBuilder::new(dir.path(), 1, 1).unwrap();
    builder.add("apple", b"fruit").unwrap();
    builder.add("banana", b"fruit").unwrap();
    builder.finish(&path).unwrap();

    let index = IndexFile::open(&path).unwrap();
    let transposed = index.fuzzy("appel", 2, 10).unwrap();
    assert!(
        transposed
            .iter()
            .any(|(word, dist)| word == "apple" && *dist == 1)
    );
    let omitted = index.fuzzy("aple", 2, 10).unwrap();
    assert!(
        omitted
            .iter()
            .any(|(word, dist)| word == "apple" && *dist == 1)
    );

    let upper_dir = tempfile::tempdir().unwrap();
    let upper_path = upper_dir.path().join("fuzzy-upper.idx");
    let mut upper_builder = IndexBuilder::new(upper_dir.path(), 1, 1).unwrap();
    upper_builder.add("Apple", b"fruit").unwrap();
    upper_builder.finish(&upper_path).unwrap();
    let upper_index = IndexFile::open(&upper_path).unwrap();
    let matched = upper_index.fuzzy("aple", 2, 10).unwrap();
    assert!(
        matched
            .iter()
            .any(|(word, dist)| word == "Apple" && *dist == 1)
    );
}

fn build_store_with_index(
    entries: &[(&str, &[u8])],
) -> (tempfile::TempDir, DictionaryStore, String) {
    let temp = tempfile::tempdir().unwrap();
    let config_dir = temp.path().join("config");
    let data_dir = temp.path().join("data");
    let dict_dir = temp.path().join("dicts");
    fs::create_dir_all(&dict_dir).unwrap();
    let mdx = dict_dir.join("test.mdx");
    fs::write(&mdx, b"dummy").unwrap();
    let store = DictionaryStore::new(&config_dir, &data_dir).unwrap();
    let outcome = store.add_paths(&[mdx]).unwrap();
    assert_eq!(outcome.added.len(), 1);
    let id = outcome.added[0].id.clone();

    let build_tmp = temp.path().join("build-tmp");
    let mut builder = IndexBuilder::new(&build_tmp, 1, 1).unwrap();
    for (key, definition) in entries {
        builder.add(key, definition).unwrap();
    }
    builder
        .finish(&store.index_dir().join(format!("{id}.idx")))
        .unwrap();
    (temp, store, id)
}

#[test]
fn store_adjacent_entry_steps_through_index() {
    let (_temp, store, id) = build_store_with_index(&[
        ("apple", b"a fruit"),
        ("apply", b"to put to use"),
        ("go", b"to move"),
        ("zebra", b"animal"),
    ]);

    assert_eq!(
        store.adjacent_entry(&id, "apple", 1).as_deref(),
        Some("apply")
    );
    assert_eq!(
        store.adjacent_entry(&id, "go", -1).as_deref(),
        Some("apply")
    );
    assert!(store.adjacent_entry(&id, "zebra", 1).is_none());
    assert!(store.adjacent_entry(&id, "apple", -1).is_none());
}

#[test]
fn store_fuzzy_suggest_handles_lemmas_and_typos() {
    let (_temp, store, _id) = build_store_with_index(&[
        ("apple", b"a fruit"),
        ("apply", b"to put to use"),
        ("go", b"to move"),
        ("zebra", b"animal"),
    ]);

    let lemma = store.fuzzy_suggest_with_tags("went", &[]);
    assert_eq!(lemma.first().map(|s| s.word.as_str()), Some("go"));
    assert!(lemma.first().unwrap().dicts.contains(&"test".to_string()));

    let fuzzy = store.fuzzy_suggest_with_tags("aple", &[]);
    assert!(fuzzy.iter().any(|s| s.word == "apple"));
}

#[test]
fn legacy_settings_json_uses_new_defaults() {
    let settings: Settings = serde_json::from_str(r#"{"theme":"dark","fontSize":18}"#).unwrap();
    assert_eq!(settings.theme, "dark");
    assert_eq!(settings.font_size, 18);
    assert_eq!(settings.content_theme, "alwaysLight");
    assert_eq!(settings.line_height, 1.68);
    assert_eq!(settings.reading_width, 0);
    assert!(!settings.compact_sidebar);
}
