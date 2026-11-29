use std::{path::Path, sync::Arc};

use crate::path::{FileAccess, ReadScope, RepositoryRoot};

pub fn access(path: &Path) -> Arc<FileAccess> {
    access_with_scope(path, ReadScope::Normal)
}

pub fn access_with_scope(path: &Path, scope: ReadScope) -> Arc<FileAccess> {
    Arc::new(FileAccess::new(
        Arc::new(RepositoryRoot::open(path).expect("open repository root")),
        scope,
    ))
}
