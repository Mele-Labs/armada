//! Whose pull requests are the person's, as a set of logins. `docs/concepts/fleet.md`, *Whose pull requests Fleet reads*.
//!
//! Here, below Fleet, so a subsystem can ask whether an author is the person without taking Fleet.

/// The logins that are the person's. `None` is none known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mine(Option<Vec<String>>);

impl Mine {
    pub fn of(logins: impl IntoIterator<Item = Option<String>>) -> Mine {
        let known: Vec<String> = logins
            .into_iter()
            .flatten()
            .map(|login| login.trim().to_string())
            .filter(|login| !login.is_empty())
            .collect();
        Mine((!known.is_empty()).then_some(known))
    }

    /// The first login known, **as the forge wrote it**: the account Armada is signed in as,
    /// else the forge command line's. Absent where neither is.
    pub fn login(&self) -> Option<&str> {
        self.0.as_ref()?.first().map(String::as_str)
    }

    /// Every login known, **as the forge wrote it**, the signed-in account first. Empty where none is.
    pub fn logins(&self) -> &[String] {
        self.0.as_deref().unwrap_or(&[])
    }

    /// Mine by a login known to be the person's. **Not [`Self::owns`]'s every pull request** where
    /// none is: what is read one by one must stay a handful.
    pub fn knows(&self, author: Option<&str>) -> bool {
        self.0.is_some() && author.is_some_and(|it| !it.trim().is_empty()) && self.owns(author)
    }

    pub fn owns(&self, author: Option<&str>) -> bool {
        match (&self.0, author.map(str::trim).filter(|it| !it.is_empty())) {
            (Some(known), Some(author)) => known.iter().any(|login| login.eq_ignore_ascii_case(author)),
            _ => true,
        }
    }
}
