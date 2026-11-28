use super::executor::SyncExecutor;
use crate::report::{ActionResult, Outcome};

impl SyncExecutor<'_> {
    /// 不变式：`nodes` 只保留有 entries 的记录，空壳记录无任何语义负载。
    pub(super) fn prune_empty_records(&mut self) {
        self.state.nodes.retain(|_, n| !n.entries.is_empty());
    }

    pub(super) fn record_sync_state(&mut self, results: &mut [ActionResult]) {
        for r in results.iter_mut() {
            match &r.outcome {
                Outcome::Linked | Outcome::Copied | Outcome::AlreadySynced => {
                    let already = matches!(&r.outcome, Outcome::AlreadySynced);
                    if already
                        && self
                            .state
                            .entry_hash(&r.entry.id, &r.entry.target)
                            .is_some()
                    {
                        continue;
                    }
                    let missing = if already {
                        "source missing after sync"
                    } else {
                        "source missing after link"
                    };
                    let hash = match self.fs_read.source_fingerprint(&r.entry.source) {
                        Ok(Some(fingerprint)) => fingerprint.0,
                        Ok(None) => {
                            r.outcome = Outcome::Failed(missing.into());
                            continue;
                        }
                        Err(e) => {
                            r.outcome = Outcome::Failed(format!("hash read failed: {e}"));
                            continue;
                        }
                    };
                    self.state
                        .upsert_node_record(&r.entry.id)
                        .entries
                        .insert(r.entry.target.clone(), hash);
                }
                Outcome::Unlinked | Outcome::Restored | Outcome::Removed => {
                    self.state.remove_entry(&r.entry.id, &r.entry.target);
                }
                _ => {}
            }
        }
    }
}
