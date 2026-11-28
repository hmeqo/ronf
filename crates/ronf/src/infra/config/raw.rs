use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Raw {
    pub(super) r#mod: BTreeMap<String, RawMod>,
    pub(super) profile: BTreeMap<String, RawProfile>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(super) struct RawMod {
    pub(super) entries: Option<Vec<RawEntry>>,
    pub(super) mode: Option<String>,
    pub(super) tags: Option<Vec<String>>,
    pub(super) docs: Option<RawDocs>,
    pub(super) opt: Option<BTreeMap<String, RawOpt>>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(super) struct RawOpt {
    pub(super) entries: Option<Vec<RawEntry>>,
    pub(super) mode: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawEntry {
    pub(super) source: String,
    pub(super) target: String,
    pub(super) mode: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawProfile {
    pub(super) mods: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawDocs {
    pub(super) packages: Option<Vec<String>>,
    pub(super) notes: Option<Vec<String>>,
}
