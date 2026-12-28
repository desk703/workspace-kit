use crate::{Directory, Result, Workspace};
impl Workspace {
    pub(crate) fn domain_directory(&self, id: &str) -> Result<Directory> {
        self.directory(&format!("domains/{id}"))
    }
}
