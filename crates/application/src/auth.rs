//! Installation privileges never enter operation authorization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Manager,
    Contributor,
    Viewer,
    Read,
    Ingest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Read,
    Submit,
    Annotate,
    EditOwn,
    EditOther,
    Upload,
    Members,
    Manage,
    Revoke,
    Audit,
    Archive,
    Reopen,
    Issue,
    Download,
    ReviewEvidence,
    ApproveExport,
    DeliverExport,
    Retain,
    ListTokens,
}

impl Role {
    pub fn allows(self, action: Action, archived: bool) -> bool {
        use Action::*;
        use Role::{Contributor, Ingest, Manager};
        match action {
            Read => self != Ingest,
            Members | Audit | Revoke | ListTokens => self == Manager,
            Reopen => self == Manager && archived,
            _ if archived => false,
            Submit => matches!(self, Manager | Contributor | Ingest),
            Annotate | Upload | EditOwn => matches!(self, Manager | Contributor),
            Manage | Archive | Issue => self == Manager,
            EditOther | ApproveExport | ReviewEvidence | Download | DeliverExport | Retain => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Action::*, Role};
    #[test]
    fn complete_matrix() {
        let actions = [
            Read,
            Submit,
            Annotate,
            EditOwn,
            EditOther,
            Upload,
            Members,
            Manage,
            Revoke,
            Audit,
            Archive,
            Reopen,
            Issue,
            Download,
            ReviewEvidence,
            ApproveExport,
            DeliverExport,
            Retain,
            ListTokens,
        ];
        for (role, active, archived) in [
            (Role::Manager, "1111011111101000001", "1000001011010000001"),
            (
                Role::Contributor,
                "1111010000000000000",
                "1000000000000000000",
            ),
            (Role::Viewer, "1000000000000000000", "1000000000000000000"),
            (Role::Read, "1000000000000000000", "1000000000000000000"),
            (Role::Ingest, "0100000000000000000", "0000000000000000000"),
        ] {
            for (state, expected) in [(false, active), (true, archived)] {
                assert_eq!(actions.len(), expected.len());
                for (action, bit) in actions.into_iter().zip(expected.bytes()) {
                    assert_eq!(
                        role.allows(action, state),
                        bit == b'1',
                        "{role:?} {action:?} archived={state}"
                    );
                }
            }
        }
    }
}
