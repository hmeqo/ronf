//! State schema v1: the version is required, only 1 is accepted.

use std::{collections::BTreeMap, fs};

use ronf::infra::state::TomlStateRepo;
use ronf_core::{
    ids::{ModName, NodeId},
    paths::SystemPath,
    ports::StateStore,
    state::{NodeRecord, StateSnapshot},
};
use tempfile::TempDir;

#[test]
fn missing_schema_version_is_rejected() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("state.toml");
    fs::write(&path, "enabled = []\n").unwrap();

    let err = TomlStateRepo::new(path).load().unwrap_err();
    assert!(
        err.to_string().contains("schema_version"),
        "missing version must be named: {err}"
    );
}

#[test]
fn newer_schema_version_is_rejected() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("state.toml");
    fs::write(&path, "schema_version = 2\n").unwrap();

    let err = TomlStateRepo::new(path).load().unwrap_err();
    assert!(err.to_string().contains("schema_version 2"));
}

#[test]
fn v1_round_trips_and_saves_deterministically() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("state.toml");
    let mut snapshot = StateSnapshot::default();
    snapshot.enabled.insert(NodeId::Mod(ModName::from("fish")));
    snapshot.nodes.insert(
        NodeId::Mod(ModName::from("fish")),
        NodeRecord {
            entries: BTreeMap::from([(SystemPath("/target/fish".into()), "h".to_string())]),
        },
    );

    let mut repo = TomlStateRepo::new(path.clone());
    repo.save(&snapshot).unwrap();
    let first = fs::read_to_string(&path).unwrap();
    repo.save(&snapshot).unwrap();
    let second = fs::read_to_string(&path).unwrap();

    assert_eq!(
        first, second,
        "saving the same snapshot must be byte-stable"
    );
    assert!(first.starts_with("schema_version = 1"));
    let reloaded = TomlStateRepo::new(path).load().unwrap();
    assert_eq!(reloaded, snapshot);
}
