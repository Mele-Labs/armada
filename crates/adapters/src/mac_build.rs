//! Whether a `cargo` run builds only the new Mac app, `crates/armada-mac`: a Cargo workspace of its own,
//! with its own `target/`, so building it grows no output of the root workspace.

/// A directory as lexical components, or `None` where a line cannot say where it stands.
#[derive(Clone)]
pub(crate) struct Standing(Option<Vec<String>>);

impl Standing {
    /// Standing in the gate's `cwd`; an empty or relative one is nowhere known.
    pub(crate) fn at(cwd: &str) -> Self {
        Self(cwd.starts_with('/').then(|| joined(Vec::new(), cwd)))
    }

    /// Where a line stands after `segment`, which moves it only when it is a plain `cd` to one readable path.
    /// A `cd` that opens a subshell or brace group is not followed, so the build after it stays refused.
    pub(crate) fn after(&self, segment: &str) -> Self {
        let mut words = segment.split_whitespace();
        if words.next() != Some("cd") {
            return self.clone();
        }
        let args: Vec<&str> = words.filter(|word| !["--", "-P", "-L"].contains(word)).collect();
        let [target] = args[..] else { return Self(None) };
        let Some(target) = plain(target) else { return Self(None) };
        let base = if target.starts_with('/') { Some(Vec::new()) } else { self.0.clone() };
        Self(base.map(|base| joined(base, target)))
    }

    /// Whether `cargo` with these arguments builds only the app: the manifest it names is the app's, or,
    /// naming none, the directory it runs in is the app's or under it. `-p armada-mac` from the root is not
    /// either, since the root workspace does not hold the app.
    pub(crate) fn builds_only_the_app(&self, args: &[&str]) -> bool {
        let args: Vec<&str> = args.iter().copied().take_while(|word| *word != "--").collect();
        if args.contains(&"-C") {
            return false;
        }
        match manifest_path(&args) {
            Some(path) => plain(path).is_some_and(|path| {
                let parts = joined(self.0.clone().unwrap_or_default(), path);
                parts.ends_with(&["crates".into(), "armada-mac".into(), "Cargo.toml".into()])
            }),
            None => self.0.as_deref().is_some_and(|parts| parts.windows(2).any(|pair| pair == ["crates", "armada-mac"])),
        }
    }
}

/// The value of the last `--manifest-path`, empty where it has none.
fn manifest_path<'a>(args: &[&'a str]) -> Option<&'a str> {
    let mut found = None;
    let mut words = args.iter().copied();
    while let Some(word) = words.next() {
        if word == "--manifest-path" {
            found = Some(words.next().unwrap_or_default());
        } else if let Some(value) = word.strip_prefix("--manifest-path=") {
            found = Some(value);
        }
    }
    found
}

/// `path` with its quotes off, or `None` where it is anything but plain text: a variable, a home, a glob.
fn plain(path: &str) -> Option<&str> {
    let path = ['\'', '"'].into_iter().find_map(|quote| path.strip_prefix(quote)?.strip_suffix(quote)).unwrap_or(path);
    let readable = !path.is_empty() && !path.contains(['$', '`', '~', '*', '?', '[', '{', '(', ')', '\\', '\'', '"']);
    readable.then_some(path)
}

/// `base` walked along `path`, `.` and `..` resolved in text alone.
fn joined(mut base: Vec<String>, path: &str) -> Vec<String> {
    if path.starts_with('/') {
        base.clear();
    }
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                base.pop();
            }
            name => base.push(name.to_string()),
        }
    }
    base
}
