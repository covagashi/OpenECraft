//! Verification of an incoming project (queries.md, "Comparison"): one read-only run of the
//! comparison with a reference, the data check and the checks, of which only the findings the
//! reference does not have count as new, and the planning rules.

use openecraft_core::compare::changes::{changes, ObjectChange};
use openecraft_core::issue::{Issue, Severity};
use openecraft_core::model::Project;
use openecraft_core::rules::{self, CheckResult, Level};
use openecraft_core::verify::Verification;
use std::collections::BTreeSet;

/// The report of a verification.
#[derive(Clone, Debug)]
pub struct Incoming {
    /// What changed from the reference to the incoming project.
    pub changes: Vec<ObjectChange>,
    /// The data check of the incoming project, with the counts of all its check findings.
    pub data: Verification,
    /// Findings of the checks the reference does not have (by finding key).
    pub new_findings: Vec<Issue>,
    /// The rules of the planning rule sets that the incoming project violates.
    pub rules: Vec<CheckResult>,
}

impl Incoming {
    /// No error in the data, among the new findings and among the violated rules.
    pub fn passed(&self) -> bool {
        self.data.count(Severity::Error) == 0
            && !self.new_findings.iter().any(|i| i.severity == Severity::Error)
            && !self.rules.iter().any(|r| r.check.level == Level::Error)
    }
}

/// Verifies `incoming` against `reference` with the built-in checks; changes neither.
pub fn verify_incoming(incoming: &Project, reference: &Project) -> Incoming {
    let an = crate::checked_analysis(incoming);
    let known: BTreeSet<String> = crate::checked_analysis(reference).issues.iter().map(Issue::finding_key).collect();
    let new_findings = an.issues.iter().filter(|i| !known.contains(&i.finding_key())).cloned().collect();
    let rules = rules::verify(incoming, &an.connections).into_iter().filter(|r| !r.failed.is_empty()).collect();
    Incoming { changes: changes(reference, incoming), data: openecraft_core::verify::verify_with(incoming, &an), new_findings, rules }
}

#[cfg(test)]
mod tests;
