use super::executor::SyncExecutor;
use crate::{
    decide::TargetState,
    ids::NodeId,
    paths::SystemPath,
    plan::{Annotation, EntryRef},
    report::Outcome,
};

impl SyncExecutor<'_> {
    /// 执行期只消费计划里的注解：`Backup` 表示首次同步备份真文件/目录；symlink 总是先删除。
    pub(super) fn prepare_target(
        &mut self,
        entry: &EntryRef,
        annotation: Annotation,
    ) -> anyhow::Result<Option<crate::state::BackupRecord>> {
        match self.fs_read.target_state(&entry.target, &entry.source)? {
            TargetState::Symlink { .. } => {
                self.fs_write.remove(&entry.target)?;
                return Ok(None);
            }
            TargetState::Missing => return Ok(None),
            TargetState::File | TargetState::Dir => {}
        }
        if annotation != Annotation::Backup {
            return Ok(None);
        }
        let Some(record) = self.backup.backup(&entry.id, &entry.target)? else {
            return Ok(None);
        };
        self.state.backups.push(record.clone());
        Ok(Some(record))
    }

    pub(super) fn fail_with_rollback(
        &mut self,
        backup: Option<crate::state::BackupRecord>,
        error: crate::error::DomainError,
        op: &str,
    ) -> Outcome {
        let Some(record) = backup else {
            return Outcome::Failed(format!("{op}: {error}"));
        };
        self.state.backups.retain(|b| b != &record);
        match self.backup.restore(&record) {
            Ok(_) => Outcome::Failed(format!("{op}: {error}")),
            Err(restore) => Outcome::Failed(format!("{op}: {error}; restore failed: {restore}")),
        }
    }

    pub(super) fn restore_backup(&mut self, id: &NodeId, target: &SystemPath) -> Outcome {
        let Some(record) = self.state.take_backup(id, target) else {
            return self
                .fs_write
                .remove(target)
                .map(|_| Outcome::Removed)
                .unwrap_or_else(|e| Outcome::Failed(e.to_string()));
        };
        match self.backup.restore(&record) {
            Ok(true) => Outcome::Restored,
            Ok(false) => self
                .fs_write
                .remove(target)
                .map(|_| Outcome::Removed)
                .unwrap_or_else(|e| Outcome::Failed(e.to_string())),
            Err(e) => {
                self.state.backups.push(record);
                Outcome::Failed(format!("restore: {e}"))
            }
        }
    }
}
