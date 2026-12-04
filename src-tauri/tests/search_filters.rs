//! Search filters (S4, S8): long forms, short forms and `#x` combine with words.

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
fn folder_filter_matches_path_prefixes_and_subfolders() {
    let (_root, _data, index) = fixture();
    assert_eq!(titles(&index, "folder:proyectos palabra"), ["Alfa", "Delta", "Eps"]);
    assert_eq!(titles(&index, "folder:\"Proyectos/Sub\""), ["Delta"]);
    assert_eq!(titles(&index, "folder:/Proyectos/"), ["Alfa", "Delta"]);
    assert_eq!(titles(&index, "folder:Proy"), ["Alfa", "Delta", "Eps"]);
}

#[test]
fn tag_and_source_filters_accept_case_insensitive_aliases_and_prefixes() {
    let (_root, _data, index) = fixture();
    for query in ["T:PRoY alfa", "Tag:PRoY alfa", "#PRoY alfa", "t:#proy alfa"] {
        assert_eq!(titles(&index, query), ["Alfa"], "{query}");
    }
    for query in ["S:AG palabra", "source:AG palabra"] {
        assert_eq!(titles(&index, query), ["Delta"], "{query}");
    }
    assert!(titles(&index, "t:proy s:ag").is_empty());
}

#[test]
fn short_folder_filter_matches_only_folders_and_accepts_quoted_prefixes() {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(root.path());
    vault.create_in("Diario/2026/12", "Daily", "---\nsource: agent\n---\n#proyecto").unwrap();
    vault.create_in("Diario/1999", "Old", "").unwrap();
    vault.create("Diario reference", "").unwrap();
    vault.create_in("Álbum abierto/Sub", "Photo", "").unwrap();
    let index = Index::open(data.path(), vault.path()).unwrap();
    assert_eq!(titles(&index, "F:Dia"), ["Daily", "Old"]);
    assert_eq!(titles(&index, "f:Diario/20"), ["Daily"]);
    assert_eq!(titles(&index, "f:\"álbum ab\""), ["Photo"]);
    for query in ["f:Di_rio", "f:Dia%", r"f:Dia\", "t:pr%", "s:a_ent"] {
        assert!(titles(&index, query).is_empty(), "{query}");
    }
}

#[test]
fn empty_filters_and_unknown_prefixes_are_harmless() {
    let (_root, _data, index) = fixture();
    assert!(index.search("tag:").unwrap().is_empty());
    assert!(index.search("folder:\"").unwrap().is_empty());
    assert!(index.search("http://x \"* (-").unwrap().is_empty());
    assert_eq!(titles(&index, "tag: alfa"), ["Alfa"]);
}
