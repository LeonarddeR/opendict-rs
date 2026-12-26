//! Integration tests — full dictionary load and search lifecycle.
//!
//! Uses the complete testdict.* fixture set.

use std::path::PathBuf;

use opendict::stardict::StarDictDictionary as Dictionary;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

// ── Full lifecycle ───────────────────────────────────────────────────

#[test]
fn load_dictionary_from_fixtures() {
    let dict = Dictionary::open(&fixtures_dir(), "testdict");
    assert!(dict.is_ok(), "Should load dictionary from fixture files");
}

#[test]
fn list_all_words_from_index() {
    let dict = Dictionary::open(&fixtures_dir(), "testdict").unwrap();
    let words = dict.word_list();
    assert_eq!(words, vec!["another", "foo", "lorem", "some word"]);
}

#[test]
fn lookup_foo_returns_bar() {
    let dict = Dictionary::open(&fixtures_dir(), "testdict").unwrap();
    let results = dict.lookup("foo").unwrap().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].type_id, 'm');
    assert_eq!(std::str::from_utf8(&results[0].data).unwrap(), "bar");
}

#[test]
fn lookup_another_returns_translat() {
    let dict = Dictionary::open(&fixtures_dir(), "testdict").unwrap();
    let results = dict.lookup("another").unwrap().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].type_id, 'm');
    assert_eq!(
        std::str::from_utf8(&results[0].data).unwrap(),
        "translat"
    );
}

#[test]
fn lookup_some_word_returns_a_translation() {
    let dict = Dictionary::open(&fixtures_dir(), "testdict").unwrap();
    let results = dict.lookup("some word").unwrap().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].type_id, 'm');
    assert_eq!(
        std::str::from_utf8(&results[0].data).unwrap(),
        "a translation"
    );
}

#[test]
fn lookup_nonexistent_returns_empty() {
    let dict = Dictionary::open(&fixtures_dir(), "testdict").unwrap();
    let result = dict.lookup("nonexistent").unwrap();
    assert!(result.is_none(), "Nonexistent word should return None");
}

// ── Synonym resolution ───────────────────────────────────────────────

#[test]
fn synonym_abc_resolves_to_some_word() {
    // "abc" is a synonym pointing to index 3, which is "some word"
    let dict = Dictionary::open(&fixtures_dir(), "testdict").unwrap();
    let results = dict.lookup_synonym("abc").unwrap().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].type_id, 'm');
    assert_eq!(
        std::str::from_utf8(&results[0].data).unwrap(),
        "a translation"
    );
}

#[test]
fn synonyms_can_be_listed_with_their_word_index() {
    use opendict::Dictionary as _;
    let dict = Dictionary::open(&fixtures_dir(), "testdict").unwrap();
    assert_eq!(dict.synonym_count(), 2);
    assert_eq!(dict.synonym(0), Some(("abc", 3)));
    assert_eq!(dict.synonym(1), Some(("synonym two", 2)));
    assert_eq!(dict.synonym(2), None);
}

// ── Metadata access ─────────────────────────────────────────────────

#[test]
fn info_returns_correct_metadata() {
    use opendict::Dictionary as _;
    let dict =
        opendict::stardict::StarDictDictionary::open(&fixtures_dir(), "testdict").unwrap();
    let info = dict.info();
    assert_eq!(info.name, "A foo-bar dictionary");
    assert_eq!(info.word_count, 4);
}

// ── Multitype dictionary ─────────────────────────────────────────────

#[test]
fn load_multitype_dictionary() {
    let dict = Dictionary::open(&fixtures_dir(), "multitype");
    assert!(
        dict.is_ok(),
        "Should load multitype dictionary (no sametypesequence)"
    );
}

#[test]
fn multitype_lookup_hello() {
    let dict = Dictionary::open(&fixtures_dir(), "multitype").unwrap();
    let results = dict.lookup("hello").unwrap().unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].type_id, 'h');
    assert_eq!(results[0].data, b"<b>hello</b>");
    assert_eq!(results[1].type_id, 't');
    assert_eq!(results[1].data, b"helo");
}

#[test]
fn multitype_lookup_world() {
    let dict = Dictionary::open(&fixtures_dir(), "multitype").unwrap();
    let results = dict.lookup("world").unwrap().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].type_id, 'm');
    assert_eq!(results[0].data, b"the world");
}

// ── Error variant tests ─────────────────────────────────────────────

#[test]
fn open_nonexistent_dir_is_io_error() {
    let result = opendict::open("/nonexistent/path/to/dict");
    assert!(matches!(result, Err(opendict::Error::Io(_))));
}

#[test]
fn open_empty_dir_is_invalid_format() {
    let dir = tempfile::tempdir().unwrap();
    let result = opendict::open(dir.path());
    assert!(matches!(result, Err(opendict::Error::InvalidFormat(_))));
}

// ── dictzip random-access (.dict.dz only, multi-chunk) ───────────────
//
// The `dzdict` fixture ships *only* as `dzdict.dict.dz` (no plain `.dict`),
// forcing the dictzip code path. Its payload is ~77 KB across two 58315-byte
// chunks, so `word052` (offset > 58315) exercises inflating a chunk other than
// the first. Definitions are deterministic (see the generator).

/// The exact definition text stored for entry `i` in the `dzdict` fixture.
fn dzdict_definition(i: usize) -> String {
    let filler = "abcdefghijklmnopqrstuvwxyz0123456789 ".repeat(30);
    format!("Definition {i:03}: {filler}")
}

#[test]
fn load_dictzip_only_dictionary() {
    let dict = Dictionary::open(&fixtures_dir(), "dzdict");
    assert!(dict.is_ok(), "should load a dictzip-only (.dict.dz) dictionary");
}

#[test]
fn dictzip_lookup_in_first_chunk() {
    let dict = Dictionary::open(&fixtures_dir(), "dzdict").unwrap();
    let results = dict.lookup("word000").unwrap().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].type_id, 'h');
    assert_eq!(
        std::str::from_utf8(&results[0].data).unwrap(),
        dzdict_definition(0)
    );
}

#[test]
fn dictzip_lookup_past_first_chunk_boundary() {
    // word052 lives at offset 58552 (> CHLEN 58315), i.e. in chunk 1 — proving
    // the reader inflates a chunk other than the first.
    let dict = Dictionary::open(&fixtures_dir(), "dzdict").unwrap();
    let results = dict.lookup("word052").unwrap().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].type_id, 'h');
    assert_eq!(
        std::str::from_utf8(&results[0].data).unwrap(),
        dzdict_definition(52)
    );
}

#[test]
fn dictzip_open_does_not_write_decompressed_dict() {
    let _dict = Dictionary::open(&fixtures_dir(), "dzdict").unwrap();
    assert!(
        !fixtures_dir().join("dzdict.dict").exists(),
        "opening a .dict.dz must not write a decompressed .dict alongside it"
    );
}
