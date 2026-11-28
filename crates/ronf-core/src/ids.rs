use std::{cmp::Ordering, fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! name_newtype {
    ($name:ident, $label:literal) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }

            pub fn parse(s: &str) -> Result<Self, String> {
                if s.is_empty() {
                    return Err(concat!("empty ", $label).into());
                }
                Ok(Self(s.to_string()))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl From<String> for $name {
            fn from(s: String) -> Self {
                Self(s)
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self(s.to_string())
            }
        }

        impl FromStr for $name {
            type Err = String;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::parse(s)
            }
        }
    };
}

name_newtype!(ModName, "mod name");
name_newtype!(OptName, "opt name");
name_newtype!(ProfileName, "profile name");

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum NodeId {
    Mod(ModName),
    Opt(ModName, OptName),
}

impl NodeId {
    pub fn mod_name(&self) -> &ModName {
        match self {
            Self::Mod(m) => m,
            Self::Opt(m, _) => m,
        }
    }

    pub fn opt_name(&self) -> Option<&OptName> {
        match self {
            Self::Mod(_) => None,
            Self::Opt(_, o) => Some(o),
        }
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mod(m) => m.fmt(f),
            Self::Opt(m, o) => write!(f, "{m}.{o}"),
        }
    }
}

impl Ord for NodeId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.to_string().cmp(&other.to_string())
    }
}

impl PartialOrd for NodeId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Serialize for NodeId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for NodeId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        NodeId::try_from(s.as_str()).map_err(serde::de::Error::custom)
    }
}

impl std::str::FromStr for NodeId {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s)
    }
}

impl TryFrom<&str> for NodeId {
    type Error = String;

    fn try_from(s: &str) -> Result<Self, Self::Error> {
        if s.is_empty() {
            return Err("empty node id".into());
        }
        if s.contains("..") {
            return Err("invalid node id: empty segment".into());
        }
        match s.split_once('.') {
            Some((m, o)) => {
                if m.is_empty() || o.is_empty() {
                    return Err("empty segment".into());
                }
                if o.contains('.') {
                    return Err("opt cannot contain '.'".into());
                }
                Ok(NodeId::Opt(ModName::from(m), OptName::from(o)))
            }
            None => Ok(NodeId::Mod(ModName::from(s))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_node_ids() {
        assert_eq!(
            NodeId::try_from("kde").unwrap(),
            NodeId::Mod(ModName::from("kde"))
        );
        assert_eq!(
            NodeId::try_from("kde.base").unwrap(),
            NodeId::Opt(ModName::from("kde"), OptName::from("base"))
        );
        assert!(NodeId::try_from("").is_err());
        assert!(NodeId::try_from("a.b.c").is_err());
        assert!(NodeId::try_from("a.").is_err());
    }

    #[test]
    fn orders_by_display_string() {
        let mod_id = NodeId::Mod(ModName::from("a"));
        let opt_id = NodeId::Opt(ModName::from("a"), OptName::from("b"));
        assert!(mod_id < opt_id);
    }
}
