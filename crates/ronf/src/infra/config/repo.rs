use std::{fs, path::PathBuf};

use ronf_core::{
    config::{Config, Entry},
    error::DomainError,
    ids::{ModName, NodeId, OptName, ProfileName},
    ports::ConfigRepo,
};
use toml_edit::{DocumentMut, InlineTable, Item, Table, Value};

use super::{
    parse::{parse_mods, parse_profiles},
    raw::Raw,
};
use crate::infra::atomic::write_atomic;

#[derive(Debug)]
pub struct TomlConfigRepo {
    path: PathBuf,
}

impl TomlConfigRepo {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl ConfigRepo for TomlConfigRepo {
    fn load(&self) -> Result<Config, DomainError> {
        let content = fs::read_to_string(&self.path).map_err(DomainError::port)?;
        let raw: Raw = if content.trim().is_empty() {
            Raw::default()
        } else {
            toml::from_str(&content).map_err(DomainError::port)?
        };
        Ok(Config::new(
            parse_mods(raw.r#mod)?,
            parse_profiles(raw.profile)?,
        ))
    }

    fn add_entry(
        &mut self,
        mod_name: &ModName,
        opt_name: Option<&OptName>,
        entry: &Entry,
    ) -> Result<(), DomainError> {
        let content = fs::read_to_string(&self.path).map_err(DomainError::port)?;
        let mut doc = content.parse::<DocumentMut>().map_err(DomainError::port)?;
        let t = ensure_table(&mut doc, mod_name.as_str(), opt_name.map(OptName::as_str))?;
        let mut et = InlineTable::new();
        et.insert("source", entry.source.0.to_string_lossy().as_ref().into());
        et.insert("target", entry.target.0.to_string_lossy().as_ref().into());
        if let Some(mode) = entry.mode {
            et.insert("mode", mode.label().into());
        }
        let arr = t
            .entry("entries")
            .or_insert(entries_array())
            .as_array_mut()
            .ok_or_else(|| DomainError::ConfigInvalid("entries must be an array".into()))?;
        arr.push(Value::InlineTable(et));
        write_atomic(&self.path, &doc.to_string())?;
        Ok(())
    }

    fn remove_node(&mut self, id: &NodeId) -> Result<(), DomainError> {
        let content = fs::read_to_string(&self.path).map_err(DomainError::port)?;
        let mut doc = content.parse::<DocumentMut>().map_err(DomainError::port)?;
        let mt = doc
            .get_mut("mod")
            .ok_or_else(|| DomainError::ConfigInvalid("no [mod] section in ronf.toml".into()))?;
        let mod_t = mt
            .as_table_mut()
            .ok_or_else(|| DomainError::ConfigInvalid("[mod] must be a table".into()))?;
        match id {
            NodeId::Mod(mn) => {
                mod_t.remove(mn.as_str());
            }
            NodeId::Opt(mn, on) => {
                let opts = mod_t
                    .get_mut(mn.as_str())
                    .ok_or_else(|| DomainError::NodeNotFound(mn.to_string()))?;
                let opt_t = opts
                    .as_table_mut()
                    .ok_or_else(|| DomainError::ConfigInvalid("mod is not a table".into()))?;
                let ot = opt_t
                    .get_mut("opt")
                    .ok_or_else(|| DomainError::ConfigInvalid("no [mod.xxx.opt] table".into()))?;
                let oot = ot
                    .as_table_mut()
                    .ok_or_else(|| DomainError::ConfigInvalid("opt is not a table".into()))?;
                oot.remove(on.as_str());
            }
        }
        write_atomic(&self.path, &doc.to_string())?;
        Ok(())
    }

    fn upsert_profile(&mut self, name: &ProfileName, mods: &[ModName]) -> Result<(), DomainError> {
        let content = fs::read_to_string(&self.path).map_err(DomainError::port)?;
        let mut doc = content.parse::<DocumentMut>().map_err(DomainError::port)?;

        if let Some(item) = doc.get("profile")
            && item.as_table().is_none()
        {
            return Err(DomainError::ConfigInvalid(
                "profile must be a table, not an inline table".into(),
            ));
        }
        if !doc.contains_table("profile") {
            doc["profile"] = Item::Table(Table::new());
        }
        let pt = doc["profile"]
            .as_table_mut()
            .expect("profile must be a table — checked above");
        if let Some(entry) = pt.get(name.as_str())
            && entry.as_table().is_none()
        {
            return Err(DomainError::ConfigInvalid(format!(
                "profile '{name}' must be a table, not an inline table"
            )));
        }
        if !pt.contains_table(name.as_str()) {
            pt[name.as_str()] = Item::Table(Table::new());
        }

        let mut arr = toml_edit::Array::default();
        for m in mods {
            arr.push(m.as_str());
        }
        pt[name.as_str()]
            .as_table_mut()
            .expect("profile entry must be a table — created just above")
            .insert("mods", arr.into());

        write_atomic(&self.path, &doc.to_string())?;
        Ok(())
    }

    fn remove_profile(&mut self, name: &ProfileName) -> Result<(), DomainError> {
        let content = fs::read_to_string(&self.path).map_err(DomainError::port)?;
        let mut doc = content.parse::<DocumentMut>().map_err(DomainError::port)?;
        if let Some(pt) = doc.get_mut("profile") {
            let pt = pt.as_table_mut().ok_or_else(|| {
                DomainError::ConfigInvalid("profile must be a table, not an inline table".into())
            })?;
            pt.remove(name.as_str());
        }
        write_atomic(&self.path, &doc.to_string())?;
        Ok(())
    }
}

fn ensure_table<'d>(
    doc: &'d mut DocumentMut,
    mod_name: &str,
    opt_name: Option<&str>,
) -> Result<&'d mut toml_edit::Table, DomainError> {
    if !doc.contains_table("mod") {
        doc["mod"] = Item::Table(Table::new());
    }
    let mt = doc["mod"]
        .as_table_mut()
        .ok_or_else(|| DomainError::ConfigInvalid("mod must be a table".into()))?;

    if !mt.contains_table(mod_name) {
        mt[mod_name] = Item::Table(Table::new());
    }
    let mod_t = mt[mod_name]
        .as_table_mut()
        .ok_or_else(|| DomainError::ConfigInvalid("mod entry must be a table".into()))?;

    match opt_name {
        Some(on) => {
            if !mod_t.contains_table("opt") {
                mod_t["opt"] = Item::Table(Table::new());
            }
            let ot = mod_t["opt"]
                .as_table_mut()
                .ok_or_else(|| DomainError::ConfigInvalid("opt must be a table".into()))?;
            if !ot.contains_table(on) {
                ot[on] = Item::Table(Table::new());
            }
            ot[on]
                .as_table_mut()
                .ok_or_else(|| DomainError::ConfigInvalid("opt entry must be a table".into()))
        }
        None => Ok(mod_t),
    }
}

fn entries_array() -> Item {
    Item::Value(Value::Array(toml_edit::Array::default()))
}
