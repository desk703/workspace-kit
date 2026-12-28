use crate::{CheckIssue, Validation, Workspace};
impl Workspace {
    pub(crate) fn check_context(&self, report: &mut Validation) {
        if let Err(error) = self.directory_entry("context") {
            report.add("context", CheckIssue::Structure(error));
        }
    }
}
