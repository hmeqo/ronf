use strum::{Display, IntoStaticStr};

use super::{decide::TargetState, mode::SyncMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum EntryStatus {
    /// state 记录存在且节点启用
    Synced,
    /// 可干净重建：无记录、target 缺失/悬空/异指
    Pending,
    /// sync 无法干净修复：父路径被同名文件占据、真文件/目录占着 symlink 位
    Broken,
    SourceMissing,
    Disabled,
}

impl EntryStatus {
    pub fn label(&self) -> &'static str {
        self.into()
    }

    /// 已启用的节点绝不判成 Disabled。
    pub fn aggregate(
        statuses: impl IntoIterator<Item = EntryStatus>,
        enabled: bool,
    ) -> EntryStatus {
        fn worse(a: EntryStatus, b: EntryStatus) -> EntryStatus {
            match (a, b) {
                (EntryStatus::Broken, _) | (_, EntryStatus::Broken) => EntryStatus::Broken,
                (EntryStatus::SourceMissing, _) | (_, EntryStatus::SourceMissing) => {
                    EntryStatus::SourceMissing
                }
                (EntryStatus::Pending, _) | (_, EntryStatus::Pending) => EntryStatus::Pending,
                _ => EntryStatus::Synced,
            }
        }
        if !enabled {
            return EntryStatus::Disabled;
        }
        let mut worst: Option<EntryStatus> = None;
        for e in statuses {
            if e == EntryStatus::Disabled {
                continue;
            }
            worst = Some(match worst {
                None => e,
                Some(w) => worse(w, e),
            });
        }
        worst.unwrap_or(EntryStatus::Synced)
    }
}

/// Light FS status: stat/read_link level, no hashing.
pub fn derive(
    enabled: bool,
    source_exists: bool,
    recorded: bool,
    parent_blocked: bool,
    target: &TargetState,
    mode: SyncMode,
) -> EntryStatus {
    if !enabled {
        return EntryStatus::Disabled;
    }
    if !source_exists {
        return EntryStatus::SourceMissing;
    }
    if !recorded {
        return EntryStatus::Pending;
    }
    if parent_blocked {
        return EntryStatus::Broken;
    }
    match target {
        TargetState::Missing => EntryStatus::Pending,
        TargetState::Symlink {
            points_to_source: true,
        } => EntryStatus::Synced,
        TargetState::Symlink {
            points_to_source: false,
        } => EntryStatus::Pending,
        TargetState::File | TargetState::Dir => match mode {
            SyncMode::Copy => EntryStatus::Synced,
            SyncMode::Symlink => EntryStatus::Broken,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_disabled_when_not_enabled() {
        assert_eq!(
            EntryStatus::aggregate([EntryStatus::Pending, EntryStatus::Broken], false),
            EntryStatus::Disabled
        );
    }

    #[test]
    fn aggregate_empty_is_synced() {
        assert_eq!(EntryStatus::aggregate([], true), EntryStatus::Synced);
    }

    #[test]
    fn aggregate_all_disabled_is_synced() {
        assert_eq!(
            EntryStatus::aggregate([EntryStatus::Disabled, EntryStatus::Disabled], true),
            EntryStatus::Synced
        );
    }

    #[test]
    fn aggregate_broken_beats_pending() {
        assert_eq!(
            EntryStatus::aggregate([EntryStatus::Pending, EntryStatus::Broken], true),
            EntryStatus::Broken
        );
    }

    #[test]
    fn aggregate_source_missing_beats_pending() {
        assert_eq!(
            EntryStatus::aggregate([EntryStatus::Pending, EntryStatus::SourceMissing], true),
            EntryStatus::SourceMissing
        );
    }

    #[test]
    fn aggregate_all_synced_is_synced() {
        assert_eq!(
            EntryStatus::aggregate([EntryStatus::Synced, EntryStatus::Synced], true),
            EntryStatus::Synced
        );
    }

    #[test]
    fn derive_precedence_and_modes() {
        use TargetState::*;
        let symlink_source = Symlink {
            points_to_source: true,
        };
        assert_eq!(
            derive(false, true, true, false, &File, SyncMode::Copy),
            EntryStatus::Disabled
        );
        assert_eq!(
            derive(true, false, false, false, &Missing, SyncMode::Symlink),
            EntryStatus::SourceMissing
        );
        assert_eq!(
            derive(true, true, false, true, &File, SyncMode::Copy),
            EntryStatus::Pending
        );
        assert_eq!(
            derive(true, true, true, true, &Missing, SyncMode::Copy),
            EntryStatus::Broken
        );
        assert_eq!(
            derive(true, true, true, false, &symlink_source, SyncMode::Symlink),
            EntryStatus::Synced
        );
        assert_eq!(
            derive(true, true, true, false, &Dir, SyncMode::Copy),
            EntryStatus::Synced
        );
        assert_eq!(
            derive(true, true, true, false, &Dir, SyncMode::Symlink),
            EntryStatus::Broken
        );
    }
}
