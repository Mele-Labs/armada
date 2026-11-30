//! Dead object files: a debug build's loose `.o` files that no binary of the profile names are
//! removed behind cargo's lock, and nothing is removed that a binary names or that could not be
//! checked. The reader of a binary is injected, so this runs where there is no Mach-O.

use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::leasing::disk::{dead_objects, prune_with, PruneMemory, Pruned};
use crate::tests::repo::TempRepo;

/// The first bytes of a 64-bit Mach-O.
const MACH_O: [u8; 4] = [0xcf, 0xfa, 0xed, 0xfe];

/// A `target/debug` with `deps/`, tagged as cargo tags it, holding one binary.
struct Folder {
    _scratch: TempRepo,
    target: PathBuf,
}

impl Folder {
    fn new() -> Folder {
        let scratch = TempRepo::empty();
        let target = scratch.root().join("target");
        std::fs::create_dir_all(target.join("debug/deps")).unwrap();
        std::fs::write(target.join("CACHEDIR.TAG"), "Signature: 8a477f597d28d172789f06886806bc55\n").unwrap();
        std::fs::write(target.join("debug/.cargo-lock"), "").unwrap();
        let folder = Folder { _scratch: scratch, target };
        folder.image("app-1");
        folder
    }

    fn deps(&self) -> PathBuf {
        self.target.join("debug/deps")
    }

    fn image(&self, name: &str) -> PathBuf {
        let path = self.deps().join(name);
        let mut bytes = MACH_O.to_vec();
        bytes.extend([0u8; 64]);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn object(&self, name: &str) -> PathBuf {
        let path = self.deps().join(name);
        std::fs::write(&path, vec![1u8; 16 * 1024]).unwrap();
        path
    }
}

/// A reader that says every image names `named`.
fn naming(named: &[&Path]) -> impl Fn(&Path) -> Option<HashSet<PathBuf>> {
    let named: HashSet<PathBuf> = named.iter().map(|path| path.to_path_buf()).collect();
    move |_| Some(named.clone())
}

#[test]
fn an_object_no_binary_names_is_dead_and_one_it_names_is_not() {
    let loose = [PathBuf::from("/t/deps/a.o"), PathBuf::from("/t/deps/b.o")];
    // The symbol table spells the folder another way (a symlink, a moved checkout): the name decides.
    let referenced = HashSet::from([PathBuf::from("/elsewhere/deps/a.o")]);

    assert_eq!(dead_objects(&loose, &referenced), vec![PathBuf::from("/t/deps/b.o")]);
    assert_eq!(dead_objects(&loose, &HashSet::new()).len(), 2);
}

#[test]
fn a_prune_removes_the_dead_object_keeps_the_referenced_one_and_counts_what_it_freed() {
    let folder = Folder::new();
    let live = folder.object("app-1.cgu0.aaaa.rcgu.o");
    let dead = folder.object("app-1.cgu0.bbbb.rcgu.o");
    let also_dead = folder.object("app-1.cgu1.cccc.rcgu.o");
    std::fs::write(folder.deps().join("libapp-1.rlib"), "an archive, not an object").unwrap();

    let done = prune_with(&folder.target, &naming(&[&live]), None);

    assert!(live.exists(), "a binary names it");
    assert!(!dead.exists() && !also_dead.exists());
    assert!(folder.deps().join("libapp-1.rlib").exists(), "only objects are touched");
    assert_eq!(done.files, 2);
    assert!(done.freed >= 2 * 16 * 1024, "the blocks of both files: {}", done.freed);
}

#[test]
fn an_object_with_another_link_frees_nothing_until_its_last_link_goes() {
    let folder = Folder::new();
    let dead = folder.object("app-1.cgu0.bbbb.rcgu.o");
    // The incremental cache keeps its own name for the same inode.
    std::fs::create_dir_all(folder.target.join("debug/incremental")).unwrap();
    std::fs::hard_link(&dead, folder.target.join("debug/incremental/cgu0.o")).unwrap();

    let done = prune_with(&folder.target, &naming(&[]), None);

    assert!(!dead.exists());
    assert_eq!(done, Pruned { freed: 0, files: 1 });
}

#[test]
fn a_profile_whose_binary_cannot_be_read_is_left_alone() {
    let folder = Folder::new();
    folder.image("app-2");
    let object = folder.object("app-1.cgu0.bbbb.rcgu.o");
    let reads = Cell::new(0);
    // One of the two reads, so the objects the other names would be taken for dead.
    let one_fails = |_: &Path| {
        reads.set(reads.get() + 1);
        (reads.get() == 1).then(HashSet::new)
    };

    let done = prune_with(&folder.target, &one_fails, None);

    assert!(object.exists());
    assert_eq!(done, Pruned::default());
}

#[test]
fn a_profile_with_no_binary_to_check_against_is_left_alone() {
    let folder = Folder::new();
    std::fs::remove_file(folder.deps().join("app-1")).unwrap();
    let object = folder.object("app-1.cgu0.bbbb.rcgu.o");

    assert_eq!(prune_with(&folder.target, &naming(&[]), None), Pruned::default());
    assert!(object.exists());
}

#[test]
fn an_object_is_not_taken_for_a_binary() {
    // `.o` files open with a Mach-O header too: read as images, each would name itself.
    let folder = Folder::new();
    let object = folder.deps().join("app-1.cgu0.bbbb.rcgu.o");
    let mut bytes = MACH_O.to_vec();
    bytes.extend([0u8; 64]);
    std::fs::write(&object, bytes).unwrap();
    let read: Cell<Vec<PathBuf>> = Cell::new(Vec::new());
    let reader = |image: &Path| {
        let mut seen = read.take();
        seen.push(image.to_path_buf());
        read.set(seen);
        Some(HashSet::new())
    };

    prune_with(&folder.target, &reader, None);

    assert_eq!(read.take(), vec![folder.deps().join("app-1")]);
    assert!(!object.exists());
}

#[test]
fn a_folder_whose_cargo_lock_is_held_is_skipped() {
    for lock in [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"] {
        let folder = Folder::new();
        let object = folder.object("app-1.cgu0.bbbb.rcgu.o");
        let path = folder.target.join("debug").join(lock);
        std::fs::write(&path, "").unwrap();
        let building = std::fs::File::options().read(true).write(true).open(&path).unwrap();
        building.try_lock().unwrap();

        let held = prune_with(&folder.target, &naming(&[]), None);
        assert_eq!(held, Pruned::default(), "{lock} is held");
        assert!(object.exists(), "{lock} is held");

        drop(building);
        assert_eq!(prune_with(&folder.target, &naming(&[]), None).files, 1, "{lock} is let go");
    }
}

#[test]
fn a_profile_not_built_in_since_the_last_prune_is_not_read_again() {
    let folder = Folder::new();
    folder.object("app-1.cgu0.bbbb.rcgu.o");
    let reads = Cell::new(0);
    let counting = |_: &Path| {
        reads.set(reads.get() + 1);
        Some(HashSet::new())
    };
    let mut memory = PruneMemory::default();

    prune_with(&folder.target, &counting, Some(&mut memory));
    let after_first = reads.get();
    assert_eq!(prune_with(&folder.target, &counting, Some(&mut memory)), Pruned::default());
    assert_eq!(reads.get(), after_first, "nothing was built, so nothing was read");

    // A rebuild adds an object, which moves the folder's mtime.
    std::thread::sleep(std::time::Duration::from_millis(30));
    folder.object("app-1.cgu0.dddd.rcgu.o");
    assert_eq!(prune_with(&folder.target, &counting, Some(&mut memory)).files, 1);
}
