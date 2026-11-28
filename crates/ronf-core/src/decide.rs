use super::{mode::SyncMode, plan::SkipReason};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetState {
    Missing,
    File,
    Dir,
    Symlink { points_to_source: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    Absent,
    Match,
    Mismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Link,
    Copy,
    UpToDate,
    Skip(SkipReason),
}

/// Pure drift decision: what to do for one entry, given the mode, the state
/// record, and the observed target. Errors (missing source, blocked parent)
/// are decided before this function and never enter the table.
pub fn decide(mode: SyncMode, recorded: Recorded, target: &TargetState) -> Decision {
    match mode {
        SyncMode::Symlink => match target {
            TargetState::Missing => Decision::Link,
            TargetState::Symlink {
                points_to_source: true,
            } => Decision::UpToDate,
            TargetState::Symlink {
                points_to_source: false,
            } => Decision::Link,
            TargetState::File => match recorded {
                Recorded::Absent => Decision::Link,
                Recorded::Match | Recorded::Mismatch => Decision::Skip(SkipReason::Failed(
                    "target is a file in a symlink slot; remove it first".into(),
                )),
            },
            TargetState::Dir => match recorded {
                Recorded::Absent => Decision::Link,
                Recorded::Match | Recorded::Mismatch => Decision::Skip(SkipReason::Failed(
                    "target is a directory in a symlink slot; remove it first".into(),
                )),
            },
        },
        SyncMode::Copy => match target {
            TargetState::File | TargetState::Dir if recorded == Recorded::Match => {
                Decision::UpToDate
            }
            _ => Decision::Copy,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symlink_mode_links_missing_and_foreign_links() {
        assert_eq!(
            decide(SyncMode::Symlink, Recorded::Absent, &TargetState::Missing),
            Decision::Link
        );
        assert_eq!(
            decide(
                SyncMode::Symlink,
                Recorded::Match,
                &TargetState::Symlink {
                    points_to_source: false
                }
            ),
            Decision::Link
        );
        assert_eq!(
            decide(
                SyncMode::Symlink,
                Recorded::Match,
                &TargetState::Symlink {
                    points_to_source: true
                }
            ),
            Decision::UpToDate
        );
    }

    #[test]
    fn symlink_mode_accepts_first_sync_over_real_paths() {
        for target in [TargetState::File, TargetState::Dir] {
            assert_eq!(
                decide(SyncMode::Symlink, Recorded::Absent, &target),
                Decision::Link
            );
            assert!(matches!(
                decide(SyncMode::Symlink, Recorded::Match, &target),
                Decision::Skip(SkipReason::Failed(_))
            ));
            assert!(matches!(
                decide(SyncMode::Symlink, Recorded::Mismatch, &target),
                Decision::Skip(SkipReason::Failed(_))
            ));
        }
    }

    #[test]
    fn copy_mode_up_to_date_only_with_matching_hash_and_real_target() {
        assert_eq!(
            decide(SyncMode::Copy, Recorded::Match, &TargetState::File),
            Decision::UpToDate
        );
        assert_eq!(
            decide(SyncMode::Copy, Recorded::Match, &TargetState::Dir),
            Decision::UpToDate
        );
        assert_eq!(
            decide(SyncMode::Copy, Recorded::Mismatch, &TargetState::File),
            Decision::Copy
        );
        assert_eq!(
            decide(SyncMode::Copy, Recorded::Absent, &TargetState::Missing),
            Decision::Copy
        );
        assert_eq!(
            decide(
                SyncMode::Copy,
                Recorded::Match,
                &TargetState::Symlink {
                    points_to_source: true
                }
            ),
            Decision::Copy
        );
    }
}
