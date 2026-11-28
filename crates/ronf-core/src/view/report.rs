use crate::{
    plan::EntryRef,
    report::{DocsDiff, Outcome, SyncReport},
};

#[derive(Debug, Clone)]
pub struct ReportView {
    pub rows: Vec<ReportRow>,
    pub docs: Vec<DocsDiff>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ReportRow {
    pub entry: EntryRef,
    pub outcome: Outcome,
}

pub(crate) fn build(report: &SyncReport) -> ReportView {
    ReportView {
        rows: report
            .actions
            .iter()
            .map(|r| ReportRow {
                entry: r.entry.clone(),
                outcome: r.outcome.clone(),
            })
            .collect(),
        docs: report.docs_diffs.clone(),
        notes: report.notes.clone(),
    }
}
