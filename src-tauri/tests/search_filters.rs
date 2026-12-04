//! Search filters (S4): `tag:x`, `#x`, `folder:x` and `source:x` combine with words.

use notetaker_lib::{index::Index, vault::Vault};
use tempfile::{TempDir, tempdir};

fn fixture() -> (TempDir, TempDir, Index) {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(root.path());
    vault.create_in("Proyectos", "Alfa", "palabra alfa #proyecto").unwrap();
    vault.create("Beta", "palabra #Proyecto").unwrap();
    vault.create("Gamma", "palabra #otro").unwrap();
    vault.create_in("Proyectos/Sub", "Delta", "---\nsource: agent\n---\npalabra").unwrap();
    vault.create_in("Proyectosviejos", "Eps", "palabra").unwrap();
    let index = Index::open(data.path(), vault.path()).unwrap();
    (root, data, index)
}

fn titles(index: &Index, query: &str) -> Vec<String> {
    let mut titles: Vec<_> = index.search(query).unwrap().into_iter().map(|hit| hit.title).collect();
    titles.sort();
    titles
}

#[test]
fn tag_filter_combines_with_words() {
    let (_root, _data, index) = fixture();
    assert_eq!(titles(&index, "tag:proyecto palabra"), ["Alfa", "Beta"]);
    assert_eq!(titles(&index, "#PROYECTO palabra"), ["Alfa", "Beta"]);
    assert_eq!(titles(&index, "tag:#proyecto alfa"), ["Alfa"]);
    assert!(titles(&index, "tag:proyecto tag:otro").is_empty());
}

#[test]
fn filters_alone_list_matching_notes_without_snippets() {
    let (_root, _data, index) = fixture();
    let hits = index.search("Tag:proyecto").unwrap();
    let mut found: Vec<_> = hits.iter().map(|hit| (hit.title.as_str(), hit.snippet.as_str())).collect();
    found.sort();
    assert_eq!(found, [("Alfa", ""), ("Beta", "")]);
    assert_eq!(titles(&index, "source:AGENT"), ["Delta"]);
}

#[test]
fn folder_filter_matches_whole_segments_and_subfolders() {
    let (_root, _data, index) = fixture();
    assert_eq!(titles(&index, "folder:proyectos palabra"), ["Alfa", "Delta"]);
    assert_eq!(titles(&index, "folder:\"Proyectos/Sub\""), ["Delta"]);
    assert_eq!(titles(&index, "folder:/Proyectos/"), ["Alfa", "Delta"]);
    assert!(titles(&index, "folder:Proy").is_empty());
}

#[test]
fn empty_filters_and_unknown_prefixes_are_harmless() {
    let (_root, _data, index) = fixture();
    assert!(index.search("tag:").unwrap().is_empty());
    assert!(index.search("folder:\"").unwrap().is_empty());
    assert!(index.search("http://x \"* (-").unwrap().is_empty());
    assert_eq!(titles(&index, "tag: alfa"), ["Alfa"]);
}
