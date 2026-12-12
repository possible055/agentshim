use std::{
    env,
    fmt::Display,
    io,
    path::{Component, Path, PathBuf},
    str::FromStr,
    sync::Arc,
};

use cap_std::{
    ambient_authority,
    fs::{Dir, File, OpenOptions},
};

use super::resolved::{
    PathBackend, PathError, ResolvedPath, normalize_absolute, normalize_relative,
};
use crate::platform::path::{reject_nul, relative_from_absolute};
#[cfg(windows)]
use crate::platform::path::{validate_ambient_path, validate_root};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ReadScope {
    Normal,
    #[default]
    Unrestricted,
}

impl Display for ReadScope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Normal => formatter.write_str("normal"),
            Self::Unrestricted => formatter.write_str("unrestricted"),
        }
    }
}

impl FromStr for ReadScope {
    type Err = io::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "normal" => Ok(Self::Normal),
            "unrestricted" => Ok(Self::Unrestricted),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("read scope must be either `normal` or `unrestricted`, got `{value}`"),
            )),
        }
    }
}

#[derive(Debug)]
pub struct RepositoryRoot {
    path: PathBuf,
    capability: Arc<Dir>,
}

impl RepositoryRoot {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let input = path.as_ref();
        if !input.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "repository root must be absolute",
            ));
        }
        let path = std::fs::canonicalize(input)?;
        #[cfg(windows)]
        validate_root(&path)?;
        let capability = Dir::open_ambient_dir(&path, ambient_authority())?;
        Ok(Self {
            path,
            capability: Arc::new(capability),
        })
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn capability(&self) -> &Arc<Dir> {
        &self.capability
    }

    pub fn resolve(&self, input: &Path) -> Result<ResolvedPath, PathError> {
        reject_nul(input)?;
        let mut key = if input.is_absolute() {
            let absolute = normalize_absolute(input)?;
            relative_from_absolute(&self.path, &absolute)?
        } else {
            normalize_relative(input)?
        };
        if key.as_os_str().is_empty() {
            key.push(".");
        }
        let absolute = self.path.join(&key);
        Ok(ResolvedPath::repository(absolute, key))
    }

    pub fn create_truncated(&self, path: &ResolvedPath) -> io::Result<std::fs::File> {
        let key = path.capability_key();
        if let Some(parent) = key.parent().filter(|parent| !parent.as_os_str().is_empty())
            && !self
                .capability
                .metadata(parent)
                .is_ok_and(|metadata| metadata.is_dir())
        {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("parent directory does not exist: {}", parent.display()),
            ));
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(true);
        self.capability.open_with(key, &options).map(File::into_std)
    }

    pub fn verify(&self) -> io::Result<()> {
        self.capability.metadata(".").map(|_| ())
    }
}

#[derive(Debug)]
pub struct FileAccess {
    root: Arc<RepositoryRoot>,
    scope: ReadScope,
    codex_roots: Vec<Arc<RepositoryRoot>>,
    exact_grant: Option<PathBuf>,

    excluded_root: Option<PathBuf>,
}

pub struct SameParentReader<'a> {
    access: &'a FileAccess,
    backend: PathBackend,
    parent: PathBuf,
    directory: Option<Dir>,
}

#[cfg(windows)]
pub(crate) struct PinnedRepositoryParent<'a> {
    parent: &'a Path,
    directories: Vec<Dir>,
    leaf_options: OpenOptions,
}

#[cfg(windows)]
impl PinnedRepositoryParent<'_> {
    pub(crate) fn open_leaf(&self, path: &ResolvedPath) -> io::Result<File> {
        if path.backend != PathBackend::Repository || batch_parent(path)? != self.parent {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "candidate is outside the pinned repository directory",
            ));
        }
        let name = path.capability_key().file_name().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "missing candidate file name")
        })?;
        self.directories
            .last()
            .expect("repository parent has at least one pinned component")
            .open_with(name, &self.leaf_options)
    }
}

impl FileAccess {
    #[cfg(windows)]
    pub(crate) fn pin_repository_parent<'a>(
        &self,
        path: &'a ResolvedPath,
    ) -> io::Result<Option<PinnedRepositoryParent<'a>>> {
        use cap_std::fs::{MetadataExt as _, OpenOptionsExt as _};
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_SEQUENTIAL_SCAN, FILE_SHARE_READ,
            FILE_SHARE_WRITE,
        };

        if path.backend != PathBackend::Repository {
            return Ok(None);
        }
        let parent = batch_parent(path)?;
        if parent.as_os_str().is_empty() {
            return Ok(None);
        }
        let mut directories: Vec<Dir> = Vec::new();
        let mut directory_options = OpenOptions::new();
        directory_options
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        for component in parent.components() {
            let Component::Normal(name) = component else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid repository parent component",
                ));
            };
            let anchor = directories.last().unwrap_or(self.root.capability());
            let child = anchor.open_with(name, &directory_options)?;
            let attributes = child.metadata()?.file_attributes();
            if attributes & FILE_ATTRIBUTE_DIRECTORY == 0
                || attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
            {
                return Ok(None);
            }
            directories.push(Dir::from_std_file(child.into_std()));
        }
        let mut leaf_options = capability_read_options();
        leaf_options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_SEQUENTIAL_SCAN);
        Ok(Some(PinnedRepositoryParent {
            parent,
            directories,
            leaf_options,
        }))
    }

    #[must_use]
    pub fn new(root: Arc<RepositoryRoot>, scope: ReadScope) -> Self {
        let codex_roots = if scope == ReadScope::Normal {
            discover_codex_roots()
        } else {
            Vec::new()
        };
        Self {
            root,
            scope,
            codex_roots,
            exact_grant: None,
            excluded_root: None,
        }
    }

    #[must_use]
    pub fn with_excluded_root(mut self, root: PathBuf) -> Self {
        self.excluded_root = Some(root);
        self
    }

    pub(crate) fn excluded_walk_root(&self, base: &Path) -> io::Result<Option<PathBuf>> {
        let Some(excluded) = &self.excluded_root else {
            return Ok(None);
        };
        let canonical_base = std::fs::canonicalize(base)?;
        let canonical_excluded = std::fs::canonicalize(excluded)?;
        if canonical_base.starts_with(&canonical_excluded) {
            return Ok(Some(base.to_path_buf()));
        }
        Ok(canonical_excluded
            .strip_prefix(canonical_base)
            .ok()
            .map(|relative| base.join(relative)))
    }

    #[must_use]
    pub fn is_excluded(&self, path: &Path, file_type: Option<std::fs::FileType>) -> bool {
        let Some(excluded) = &self.excluded_root else {
            return false;
        };
        if path.starts_with(excluded) {
            return true;
        }
        if file_type.is_some_and(|kind| kind.is_symlink())
            && let Ok(canonical) = std::fs::canonicalize(path)
        {
            return canonical.starts_with(excluded);
        }
        false
    }

    #[cfg(test)]
    pub fn with_codex_roots(root: Arc<RepositoryRoot>, roots: &[&Path]) -> io::Result<Self> {
        let codex_roots = roots
            .iter()
            .map(RepositoryRoot::open)
            .map(|root| root.map(Arc::new))
            .collect::<io::Result<Vec<_>>>()?;
        Ok(Self {
            root,
            scope: ReadScope::Normal,
            codex_roots,
            exact_grant: None,
            excluded_root: None,
        })
    }

    #[must_use]
    pub fn root(&self) -> &Arc<RepositoryRoot> {
        &self.root
    }

    #[must_use]
    pub fn scope(&self) -> ReadScope {
        self.scope
    }

    pub fn with_exact_grant(&self, path: &Path) -> Result<Self, PathError> {
        reject_nul(path)?;
        if !path.is_absolute() {
            return Err(PathError::OutsideRoot);
        }
        Ok(Self {
            root: Arc::clone(&self.root),
            scope: self.scope,
            codex_roots: self.codex_roots.clone(),
            exact_grant: Some(normalize_absolute(path)?),
            excluded_root: self.excluded_root.clone(),
        })
    }

    pub fn resolve(&self, input: &Path) -> Result<ResolvedPath, PathError> {
        if input.is_absolute()
            && let Some(grant) = &self.exact_grant
        {
            let absolute = normalize_absolute(input)?;
            if &absolute == grant {
                let key = absolute
                    .file_name()
                    .map(PathBuf::from)
                    .ok_or(PathError::OutsideRoot)?;
                return Ok(ResolvedPath::ambient(absolute, key));
            }
        }
        match self.root.resolve(input) {
            Ok(path) => Ok(path),
            Err(PathError::OutsideRoot)
                if self.scope == ReadScope::Normal && input.is_absolute() =>
            {
                self.resolve_codex(input)
            }
            Err(PathError::OutsideRoot)
                if self.scope == ReadScope::Unrestricted && input.is_absolute() =>
            {
                Self::resolve_ambient(input)
            }
            Err(error) => Err(error),
        }
    }

    pub fn resolve_external_entry(
        &self,
        operation_root: &ResolvedPath,
        absolute: &Path,
    ) -> Result<ResolvedPath, PathError> {
        if !operation_root.is_external() {
            return self.resolve(absolute);
        }
        reject_nul(absolute)?;
        let absolute = normalize_absolute(absolute)?;
        let mut key = absolute
            .strip_prefix(operation_root.absolute())
            .map_err(|_| PathError::OutsideRoot)?
            .to_path_buf();
        if key.as_os_str().is_empty() {
            key.push(".");
        }
        if key
            .components()
            .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
        {
            return Err(PathError::OutsideRoot);
        }
        match operation_root.backend {
            PathBackend::Repository => unreachable!("repository paths are not external"),
            PathBackend::Codex(index) => {
                let capability_key = self.codex_roots[index].resolve(&absolute)?.key.clone();
                Ok(ResolvedPath::codex(absolute, key, capability_key, index))
            }
            PathBackend::Ambient => Ok(ResolvedPath::ambient(absolute, key)),
        }
    }

    pub fn resolve_traversal_entry(
        &self,
        operation_root: &ResolvedPath,
        absolute: &Path,
    ) -> Result<ResolvedPath, PathError> {
        if operation_root.is_external() {
            self.resolve_external_entry(operation_root, absolute)
        } else {
            self.resolve(absolute)
        }
    }

    pub fn resolve_walked_entry(
        &self,
        operation_root: &ResolvedPath,
        key: &Path,
        absolute: &Path,
    ) -> Result<ResolvedPath, PathError> {
        reject_nul(key)?;
        if key.as_os_str().is_empty()
            || key
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return self.resolve_traversal_entry(operation_root, absolute);
        }

        let expected = if operation_root.is_external() {
            operation_root.absolute().join(key)
        } else {
            self.root.path().join(key)
        };
        if expected.as_os_str() != absolute.as_os_str() {
            return self.resolve_traversal_entry(operation_root, absolute);
        }

        match operation_root.backend {
            PathBackend::Repository => Ok(ResolvedPath::repository(
                absolute.to_path_buf(),
                key.to_path_buf(),
            )),
            PathBackend::Codex(index) => {
                let operation_key = operation_root.capability_key();
                let capability_key =
                    if operation_key.as_os_str().is_empty() || operation_key == Path::new(".") {
                        key.to_path_buf()
                    } else {
                        operation_key.join(key)
                    };
                Ok(ResolvedPath::codex(
                    absolute.to_path_buf(),
                    key.to_path_buf(),
                    capability_key,
                    index,
                ))
            }
            PathBackend::Ambient => Ok(ResolvedPath::ambient(
                absolute.to_path_buf(),
                key.to_path_buf(),
            )),
        }
    }

    pub fn metadata_kind(&self, path: &ResolvedPath) -> io::Result<PathKind> {
        match path.backend {
            PathBackend::Repository => {
                let file_type = self
                    .root
                    .capability()
                    .metadata(path.capability_key())?
                    .file_type();
                Ok(PathKind::new(
                    file_type.is_file(),
                    file_type.is_dir(),
                    file_type.is_symlink(),
                ))
            }
            PathBackend::Codex(index) => self.codex_roots[index]
                .capability()
                .metadata(path.capability_key())
                .map(|metadata| metadata.file_type())
                .map(|file_type| {
                    PathKind::new(
                        file_type.is_file(),
                        file_type.is_dir(),
                        file_type.is_symlink(),
                    )
                }),
            PathBackend::Ambient => std::fs::metadata(path.absolute()).map(|metadata| {
                let file_type = metadata.file_type();
                PathKind::new(
                    file_type.is_file(),
                    file_type.is_dir(),
                    file_type.is_symlink(),
                )
            }),
        }
    }

    pub fn symlink_metadata_kind(&self, path: &ResolvedPath) -> io::Result<PathKind> {
        match path.backend {
            PathBackend::Repository => self
                .root
                .capability()
                .symlink_metadata(path.capability_key())
                .map(|metadata| metadata.file_type())
                .map(|file_type| {
                    PathKind::new(
                        file_type.is_file(),
                        file_type.is_dir(),
                        file_type.is_symlink(),
                    )
                }),
            PathBackend::Codex(index) => self.codex_roots[index]
                .capability()
                .symlink_metadata(path.capability_key())
                .map(|metadata| metadata.file_type())
                .map(|file_type| {
                    PathKind::new(
                        file_type.is_file(),
                        file_type.is_dir(),
                        file_type.is_symlink(),
                    )
                }),
            PathBackend::Ambient => std::fs::symlink_metadata(path.absolute()).map(|metadata| {
                let file_type = metadata.file_type();
                PathKind::new(
                    file_type.is_file(),
                    file_type.is_dir(),
                    file_type.is_symlink(),
                )
            }),
        }
    }

    pub fn open_read(&self, path: &ResolvedPath) -> io::Result<File> {
        if path.backend != PathBackend::Ambient {
            let options = capability_read_options();
            return match path.backend {
                PathBackend::Repository => self
                    .root
                    .capability()
                    .open_with(path.capability_key(), &options),
                PathBackend::Codex(index) => self.codex_roots[index]
                    .capability()
                    .open_with(path.capability_key(), &options),
                PathBackend::Ambient => unreachable!("ambient path handled below"),
            };
        }

        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NONBLOCK);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options
                .custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_SEQUENTIAL_SCAN);
        }
        options.open(path.absolute()).map(File::from_std)
    }

    #[cfg(all(any(test, feature = "bench-internals"), windows))]
    pub fn open_file_identity(&self, path: &ResolvedPath) -> io::Result<File> {
        use std::os::windows::fs::OpenOptionsExt as _;
        use windows_sys::Win32::Storage::FileSystem::FILE_READ_ATTRIBUTES;

        if path.backend != PathBackend::Ambient {
            let options = capability_identity_options();
            return match path.backend {
                PathBackend::Repository => self
                    .root
                    .capability()
                    .open_with(path.capability_key(), &options),
                PathBackend::Codex(index) => self.codex_roots[index]
                    .capability()
                    .open_with(path.capability_key(), &options),
                PathBackend::Ambient => unreachable!("ambient path handled below"),
            };
        }

        let mut options = std::fs::OpenOptions::new();
        options.read(true).access_mode(FILE_READ_ATTRIBUTES);
        options.open(path.absolute()).map(File::from_std)
    }

    #[cfg(all(any(test, feature = "bench-internals"), not(windows)))]
    pub fn open_file_identity(&self, path: &ResolvedPath) -> io::Result<File> {
        self.open_read(path)
    }

    #[cfg(any(test, feature = "bench-internals"))]
    pub fn open_read_same_parent_batch(
        &self,
        paths: &[ResolvedPath],
    ) -> io::Result<Vec<io::Result<File>>> {
        let Some(first) = paths.first() else {
            return Ok(Vec::new());
        };
        if paths.iter().any(|path| !first.has_same_parent(path)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "batch paths must use the same backend and parent directory",
            ));
        }
        let reader = self.open_same_parent_reader(first)?;
        Ok(paths.iter().map(|path| reader.open(path)).collect())
    }

    pub fn open_same_parent_reader(
        &self,
        first: &ResolvedPath,
    ) -> io::Result<SameParentReader<'_>> {
        let parent = batch_parent(first)?.to_path_buf();
        let directory = match first.backend {
            PathBackend::Repository => {
                Some(self.root.capability().open_dir(batch_parent_key(&parent))?)
            }
            PathBackend::Codex(index) => Some(
                self.codex_roots[index]
                    .capability()
                    .open_dir(batch_parent_key(&parent))?,
            ),
            PathBackend::Ambient => None,
        };
        Ok(SameParentReader {
            access: self,
            backend: first.backend,
            parent,
            directory,
        })
    }

    fn resolve_ambient(input: &Path) -> Result<ResolvedPath, PathError> {
        reject_nul(input)?;
        let absolute = normalize_absolute(input)?;
        #[cfg(windows)]
        validate_ambient_path(&absolute)?;
        let key = absolute
            .file_name()
            .map_or_else(|| PathBuf::from("."), PathBuf::from);
        Ok(ResolvedPath::ambient(absolute, key))
    }

    fn resolve_codex(&self, input: &Path) -> Result<ResolvedPath, PathError> {
        for (index, root) in self.codex_roots.iter().enumerate() {
            match root.resolve(input) {
                Ok(path) => {
                    let key = path
                        .absolute()
                        .file_name()
                        .map_or_else(|| PathBuf::from("."), PathBuf::from);
                    return Ok(ResolvedPath::codex(path.absolute, key, path.key, index));
                }
                Err(PathError::OutsideRoot) => {}
                Err(error) => return Err(error),
            }
        }
        Err(PathError::OutsideRoot)
    }
}

fn capability_read_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt as _;
        options.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_SEQUENTIAL_SCAN);
    }
    options
}

#[cfg(all(any(test, feature = "bench-internals"), windows))]
fn capability_identity_options() -> OpenOptions {
    use cap_std::fs::OpenOptionsExt as _;
    use windows_sys::Win32::Storage::FileSystem::FILE_READ_ATTRIBUTES;

    let mut options = OpenOptions::new();
    options.read(true).access_mode(FILE_READ_ATTRIBUTES);
    options
}

pub fn batch_parent(path: &ResolvedPath) -> io::Result<&Path> {
    let path = if path.backend == PathBackend::Ambient {
        path.absolute()
    } else {
        path.capability_key()
    };
    path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "batch path must have a parent directory",
        )
    })
}

fn batch_parent_key(parent: &Path) -> &Path {
    if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    }
}

impl SameParentReader<'_> {
    pub fn open(&self, path: &ResolvedPath) -> io::Result<File> {
        if path.backend != self.backend || batch_parent(path)? != self.parent {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "batch paths must use the same backend and parent directory",
            ));
        }
        let Some(directory) = &self.directory else {
            return self.access.open_read(path);
        };
        let name = path.capability_key().file_name().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "batch path must name a child entry",
            )
        })?;
        directory.open_with(name, &capability_read_options())
    }
}

fn discover_codex_roots() -> Vec<Arc<RepositoryRoot>> {
    let mut candidates = Vec::new();
    if let Some(codex_home) = env::var_os("CODEX_HOME").map(PathBuf::from) {
        candidates.push(codex_home.join("skills"));
        candidates.push(codex_home.join("plugins"));
    }
    let home = if cfg!(windows) {
        env::var_os("USERPROFILE").map(PathBuf::from)
    } else {
        env::var_os("HOME").map(PathBuf::from)
    };
    if let Some(home) = home {
        for relative in [
            [".codex", "skills"],
            [".codex", "plugins"],
            [".agents", "skills"],
            [".agents", "plugins"],
        ] {
            candidates.push(home.join(relative[0]).join(relative[1]));
        }
    }
    candidates.sort();
    candidates.dedup();
    candidates
        .into_iter()
        .filter_map(|path| RepositoryRoot::open(path).ok().map(Arc::new))
        .collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PathKind {
    pub is_file: bool,
    pub is_dir: bool,
    pub is_symlink: bool,
}

impl PathKind {
    fn new(is_file: bool, is_dir: bool, is_symlink: bool) -> Self {
        Self {
            is_file,
            is_dir,
            is_symlink,
        }
    }
}
