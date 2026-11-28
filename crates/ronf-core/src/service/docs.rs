use similar::{ChangeTag, TextDiff};

use crate::{
    plan::DocsSnapshot,
    report::{DiffKind, DiffLine, DocsDiff},
};

pub fn diff(snapshot: &DocsSnapshot) -> DocsDiff {
    let lines = match &snapshot.cached {
        None => {
            let mut lines = vec![DiffLine {
                kind: DiffKind::Context,
                text: "(new)".into(),
            }];
            lines.extend(snapshot.current.lines().map(|text| DiffLine {
                kind: DiffKind::Context,
                text: text.to_string(),
            }));
            lines
        }
        Some(old) => TextDiff::from_lines(old.as_str(), snapshot.current.as_str())
            .iter_all_changes()
            .map(|change| DiffLine {
                kind: match change.tag() {
                    ChangeTag::Delete => DiffKind::Remove,
                    ChangeTag::Insert => DiffKind::Add,
                    ChangeTag::Equal => DiffKind::Context,
                },
                text: change.value().trim_end_matches('\n').to_string(),
            })
            .collect(),
    };
    DocsDiff {
        mod_name: snapshot.mod_name.clone(),
        is_new: snapshot.cached.is_none(),
        lines,
    }
}

pub fn preview(docs: &[DocsSnapshot]) -> Vec<DocsDiff> {
    docs.iter().map(diff).collect()
}
