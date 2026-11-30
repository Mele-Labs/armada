//! Dead object files. A debug build on macOS keeps its debug info in the loose `.o` files rustc
//! wrote into `deps/` (`split-debuginfo=unpacked`), and each incremental rebuild links its
//! code-generation units under new names. Nothing removes the old names, so a folder fills with
//! files no binary points at: 48,062 of 48,830 in one slot's `deps/`, 110 GiB.
//!
//! A binary points at its objects by the N_OSO entries of its symbol table, so an object no image
//! of the profile lists is dead. [`dead_objects`] is that decision and is pure; [`read_image`] is
//! the one place that reads a binary, and it answers `None` where it cannot, which leaves the
//! whole profile alone. **`nm -ap` rather than a Mach-O parser**: `nm` is on every Mac that has
//! cargo, and a parser is a dependency compiled cold into every slot for one read.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use super::find::{build_folders_in, every_checkout, profiles};
use crate::leasing::trim::locks;

/// What a prune removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pruned {
    /// Bytes given back to the volume: an inode counts only where its last link went.
    pub freed: u64,
    /// Object files removed.
    pub files: u64,
}

impl std::ops::AddAssign for Pruned {
    fn add_assign(&mut self, other: Pruned) {
        self.freed += other.freed;
        self.files += other.files;
    }
}

/// What a binary refers to, or `None` where it could not be read.
pub type ReadImage<'a> = &'a dyn Fn(&Path) -> Option<HashSet<PathBuf>>;

/// What the hourly prune remembers: each profile's `deps/` as it stood when last pruned, so a
/// profile nothing has built in since is not read again. Reading a hundred binaries costs seconds.
#[derive(Debug, Default)]
pub struct PruneMemory(HashMap<PathBuf, SystemTime>);

/// The loose objects of `loose` that none of `referenced` names. **Compared by file name**: the
/// path in a symbol table is the one the linker was given, which is not always the one the
/// folder is reached by (a symlinked checkout, a moved one), and a name matching wrongly only
/// keeps a file.
pub fn dead_objects(loose: &[PathBuf], referenced: &HashSet<PathBuf>) -> Vec<PathBuf> {
    let named: HashSet<&OsStr> = referenced.iter().filter_map(|path| path.file_name()).collect();
    loose.iter().filter(|path| path.file_name().is_some_and(|name| !named.contains(name))).cloned().collect()
}

/// The objects the symbol table of `image` names, by `nm -ap`; `None` off macOS, where there is
/// nothing to prune, and where `nm` fails or is not there.
pub fn read_image(image: &Path) -> Option<HashSet<PathBuf>> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let mut child = Command::new("nm").arg("-ap").arg(image).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut text = Vec::new();
    child.stdout.take()?.read_to_end(&mut text).ok()?;
    if !child.wait().ok()?.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&text)
            .lines()
            .filter_map(|line| line.split_once(" OSO ").map(|(_, path)| PathBuf::from(path.trim())))
            .collect(),
    )
}

/// [`prune_dead_objects`] on every build folder of every checkout of `root`. **Every checkout's,
/// held slots, Main and the preview included**: a dead file is dead whoever holds the slot.
pub fn prune_repository(root: &Path, mut seen: Option<&mut PruneMemory>) -> Pruned {
    let mut done = Pruned::default();
    for target in every_checkout(root).iter().flat_map(|checkout| build_folders_in(checkout)) {
        done += prune_with(&target, &read_image, seen.as_deref_mut());
    }
    done
}

/// Every dead object of every profile of `target` removed, **behind the same locks as
/// `trim_target`** and skipped where a build holds one. A profile is left whole where any of its
/// images cannot be read, or where it has none, since an object is dead only against the images
/// it was checked against. With `seen`, a profile whose `deps/` has not changed since is skipped.
pub fn prune_with(target: &Path, read: ReadImage, mut seen: Option<&mut PruneMemory>) -> Pruned {
    let mut done = Pruned::default();
    let Some(_held) = locks(target) else {
        return done;
    };
    for profile in profiles(target) {
        let deps = profile.join("deps");
        let stamp = fs::metadata(&deps).and_then(|meta| meta.modified()).ok();
        if let (Some(memory), Some(stamp)) = (seen.as_deref(), stamp) {
            if memory.0.get(&deps) == Some(&stamp) {
                continue;
            }
        }
        done += prune_profile(&profile, read);
        if let (Some(memory), Some(stamp)) = (seen.as_deref_mut(), stamp) {
            // After the prune: removing a file moved the mtime too.
            let after = fs::metadata(&deps).and_then(|meta| meta.modified()).unwrap_or(stamp);
            memory.0.insert(deps, after);
        }
    }
    done
}

fn prune_profile(profile: &Path, read: ReadImage) -> Pruned {
    let loose = loose_objects(&profile.join("deps"));
    if loose.is_empty() {
        return Pruned::default();
    }
    let images = images_of(profile);
    if images.is_empty() {
        return Pruned::default();
    }
    let mut referenced = HashSet::new();
    for image in &images {
        match read(image) {
            Some(named) => referenced.extend(named),
            None => return Pruned::default(),
        }
    }
    let mut done = Pruned::default();
    for path in dead_objects(&loose, &referenced) {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if fs::remove_file(&path).is_ok() {
            done.files += 1;
            if meta.nlink() == 1 {
                done.freed += meta.blocks() * 512;
            }
        }
    }
    done
}

/// The `*.o` files directly in `deps`.
fn loose_objects(deps: &Path) -> Vec<PathBuf> {
    fs::read_dir(deps)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "o"))
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .collect()
}

/// The Mach-O executables and dylibs directly in `deps`, the profile directory and `examples`,
/// each inode once: a binary is in `deps` and again beside it, as a link or a copy.
fn images_of(profile: &Path) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut images = Vec::new();
    for dir in [profile.join("deps"), profile.to_path_buf(), profile.join("examples")] {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let candidate = match path.extension() {
                None => true,
                Some(ext) => ext == "dylib",
            };
            if !candidate || !entry.file_type().is_ok_and(|kind| kind.is_file()) || !is_mach_o(&path) {
                continue;
            }
            if fs::metadata(&path).is_ok_and(|meta| seen.insert((meta.dev(), meta.ino()))) {
                images.push(path);
            }
        }
    }
    images
}

/// Whether the file opens with a Mach-O or fat magic number, either byte order.
fn is_mach_o(path: &Path) -> bool {
    let mut magic = [0u8; 4];
    let read = fs::File::open(path).and_then(|mut file| file.read_exact(&mut magic));
    read.is_ok()
        && matches!(
            u32::from_be_bytes(magic),
            0xfeed_face | 0xfeed_facf | 0xcefa_edfe | 0xcffa_edfe | 0xcafe_babe | 0xbebb_afca
        )
}
