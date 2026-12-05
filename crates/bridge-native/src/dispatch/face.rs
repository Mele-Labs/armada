//! What the dispatch sheet draws, as data. Electron works each of these out in TypeScript
//! (`docs/spikes/native-titlebar-inventory/dispatch-merge-clash.md`, section 5.1); here each is a
//! small struct a walk's mock fills and the wiring later maps Fleet's values into, so a view
//! reads one and works out none: which chip leads and carries a key, the six reading states and their
//! words, the wait sentence and its cycles, the menu rows for what is typed.

use gpui::SharedString;

pub use crate::job_parts::start::{InProject, Offered};

/// What a dispatch starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Job,
}

impl Kind {
    /// The kind's word, which is also its tooltip (`DP/kinds.ts`).
    pub fn word(self) -> &'static str {
        match self {
            Kind::Job => "Job",
        }
    }

    /// The kind's registry glyph, drawn on the line.
    pub fn glyph(self) -> &'static str {
        match self {
            Kind::Job => "square-terminal",
        }
    }
}

/// How a repository chip stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Plain,
    /// The one the words name: an accent edge.
    Read,
    /// The one the request goes to: filled.
    Chosen,
}

/// A row of the picker: a project once, or a repository in no project.
#[derive(Clone, Debug)]
pub struct Chip {
    /// The repository a Job here starts in: the project's first, or the one the words name.
    pub name: SharedString,
    /// The project the Job is for; none is a repository in no project.
    pub project: Option<InProject>,
    /// The repositories of it a Job may start in; a repository in no project is its one.
    pub repositories: Vec<SharedString>,
    /// The line under its name: a project's repositories, or the Mac a copy is from.
    pub under: Option<SharedString>,
    /// What stands at its right, as the title bar's `Not set up`.
    pub detail: Option<SharedString>,
    /// The digit of its `dispatch_repository` key: the first nine chips carry one.
    pub key: Option<u8>,
    pub mark: Mark,
}

impl Chip {
    /// What the row is called: the project's name, else the repository's.
    pub fn label(&self) -> &SharedString {
        self.project.as_ref().map_or(&self.name, |project| &project.name)
    }

    /// The row's own key: a project's id, else the repository's name.
    pub fn id(&self) -> String {
        match &self.project {
            Some(project) => format!("{}/", project.id),
            None => format!("/{}", self.name),
        }
    }
}

/// The six readings of which repository the words name (`DP/DispatchPanel.tsx:95-126`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Idle,
    Detecting,
    Unresolved,
    Detected,
    Picked,
    Scoped,
}

impl Reading {
    /// What its tooltip says.
    pub fn tip(self) -> &'static str {
        match self {
            Reading::Idle => "Project",
            Reading::Detecting => "Finding the project",
            Reading::Unresolved => "No project found",
            Reading::Detected => "Found in the request",
            Reading::Picked => "Picked by you",
            Reading::Scoped => "The one the window is on",
        }
    }

    /// Its accessible name, the row's name after it where one is chosen.
    pub fn name(self, chosen: Option<&str>) -> String {
        match (self, chosen) {
            (Reading::Detecting, _) => "Project, finding".into(),
            (Reading::Unresolved, _) => "Project, not found".into(),
            (Reading::Detected | Reading::Picked | Reading::Scoped, Some(name)) => format!("Project {name}"),
            _ => "Project".into(),
        }
    }

    /// Whether the mark is drawn in the accent (a repository stands) or muted.
    pub fn found(self) -> bool {
        matches!(self, Reading::Detected | Reading::Picked | Reading::Scoped)
    }
}

/// Which part of the wait sentence a hand has set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    On,
    When,
    Base,
    Needs,
}

impl Part {
    /// The tooltip each part carries (`DP/WaitChip.tsx:12-17`).
    pub fn tip(self) -> &'static str {
        match self {
            Part::On => "The Job it waits on",
            Part::When => "When it starts",
            Part::Base => "Where it starts from",
            Part::Needs => "What it needs",
        }
    }
}

/// One part of the sentence and what it cycles through.
#[derive(Clone, Debug)]
pub struct Cycle {
    pub value: SharedString,
    pub label: SharedString,
    /// `(value, label)` of each alternative, in the order a press goes through them.
    pub options: Vec<(SharedString, SharedString)>,
}

impl Cycle {
    pub fn of(value: &str, options: &[(&str, &str)]) -> Cycle {
        let label = options.iter().find(|(one, _)| *one == value).map(|(_, label)| *label).unwrap_or(value);
        Cycle {
            value: value.to_string().into(),
            label: label.to_string().into(),
            options: options.iter().map(|(value, label)| (value.to_string().into(), label.to_string().into())).collect(),
        }
    }

    /// One step through the alternatives, wrapping; `back` goes the other way.
    pub fn moved(&self, back: bool) -> Cycle {
        let at = self.options.iter().position(|(value, _)| *value == self.value).unwrap_or(0);
        let len = self.options.len().max(1);
        let to = if back { (at + len - 1) % len } else { (at + 1) % len };
        match self.options.get(to) {
            Some((value, label)) => Cycle { value: value.clone(), label: label.clone(), options: self.options.clone() },
            None => self.clone(),
        }
    }
}

/// The sentence over the request: `Starts when [Job]'s [PR lands] · from [main] · needs [..]`.
#[derive(Clone, Debug)]
pub struct Wait {
    pub on: Offered,
    pub when: Cycle,
    pub base: Cycle,
    /// Absent where the brief asks for nothing.
    pub needs: Option<Cycle>,
    /// The parts a hand set: an accent edge and `, set by you` in the tooltip.
    pub his: Vec<Part>,
    /// The other Jobs the first part's menu offers.
    pub others: Vec<Offered>,
}

impl Wait {
    pub fn his(&self, part: Part) -> bool {
        self.his.contains(&part)
    }

    /// A tooltip: the part's own words, and that a hand set it.
    pub fn tip(&self, part: Part) -> String {
        format!("{}{}", part.tip(), if self.his(part) { ", set by you" } else { "" })
    }

    /// A part cycled by a hand.
    pub fn cycled(&mut self, part: Part, back: bool) {
        match part {
            Part::When => self.when = self.when.moved(back),
            Part::Base => self.base = self.base.moved(back),
            Part::Needs => {
                if let Some(needs) = &self.needs {
                    self.needs = Some(needs.moved(back));
                }
            }
            Part::On => return,
        }
        if !self.his.contains(&part) {
            self.his.push(part);
        }
    }

    /// The Job it waits on, chosen from the menu.
    pub fn waits_on(&mut self, id: &str) {
        let Some(at) = self.others.iter().position(|one| one.id == id) else { return };
        let was = std::mem::replace(&mut self.on, self.others[at].clone());
        self.others[at] = was;
        if !self.his.contains(&Part::On) {
            self.his.push(Part::On);
        }
    }
}

/// What a row of the `@` or `#` menu stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Job,
    File,
    PullRequest,
    Issue,
    Bug,
    Terminal,
    Feature,
    Design,
    Sketch,
    Draft,
    Page,
    Doc,
}

impl Glyph {
    pub fn icon(self) -> &'static str {
        match self {
            Glyph::Job => "square-terminal",
            Glyph::File => "file",
            Glyph::PullRequest => "git-pull-request",
            Glyph::Issue => "ticket",
            Glyph::Bug => "bug",
            Glyph::Terminal => "terminal",
            Glyph::Feature => "layers",
            Glyph::Design => crate::job_view::offer::DESIGN_GLYPH,
            Glyph::Sketch => crate::job_view::offer::form_look(ipc::ArtifactForm::Sketch).0,
            Glyph::Draft => crate::job_view::offer::form_look(ipc::ArtifactForm::Draft).0,
            Glyph::Page => crate::job_view::offer::form_look(ipc::ArtifactForm::Page).0,
            Glyph::Doc => crate::job_view::offer::form_look(ipc::ArtifactForm::Doc).0,
        }
    }

    /// The hue a design entry's or an artifact's glyph is drawn in; none draws muted.
    pub fn hue(self) -> Option<crate::look::Token> {
        match self {
            Glyph::Design => Some(crate::job_view::offer::DESIGN_HUE),
            Glyph::Sketch => Some(crate::job_view::offer::form_look(ipc::ArtifactForm::Sketch).1),
            Glyph::Draft => Some(crate::job_view::offer::form_look(ipc::ArtifactForm::Draft).1),
            Glyph::Page => Some(crate::job_view::offer::form_look(ipc::ArtifactForm::Page).1),
            Glyph::Doc => Some(crate::job_view::offer::form_look(ipc::ArtifactForm::Doc).1),
            _ => None,
        }
    }
}

/// One row of a menu.
#[derive(Clone, Debug)]
pub struct Row {
    pub glyph: Glyph,
    pub name: SharedString,
    pub says: Option<SharedString>,
    pub standing: Option<SharedString>,
    /// What choosing it writes into the request.
    pub insert: SharedString,
    /// The slug of the feature the row is, which the sheet keeps to tag it when the request is sent.
    pub feature: Option<SharedString>,
    /// The design entry or artifact the row is, which the sheet keeps to tag it when the request is sent.
    pub tag: Option<ipc::SessionTag>,
}

/// Which menu is open, by its trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    At,
    Hash,
}

/// What the `@` and `#` menus can offer, and how a typed query narrows it
/// (`DP/SessionMenu.tsx:52-123`, `:321-352`): Jobs whose title holds the query, then up to
/// [`FEATURE_ROWS`] of the project's features, then up to [`FILE_ROWS`] files once something follows the `@`; issues and pull requests, numbers first.
#[derive(Clone, Debug, Default)]
pub struct Mentions {
    pub jobs: Vec<Offered>,
    pub files: Vec<SharedString>,
    pub tickets: Vec<Ticket>,
}

pub const FILE_ROWS: usize = 5;
pub const FEATURE_ROWS: usize = 5;
pub const NUMBERED_ROWS: usize = 6;

#[derive(Clone, Debug)]
pub struct Ticket {
    pub glyph: Glyph,
    pub id: SharedString,
    pub reference: SharedString,
    pub title: SharedString,
    pub standing: Option<SharedString>,
}

impl Mentions {
    /// The menu's label (`DP/SessionMenu.tsx:353-358`).
    pub fn label(trigger: Trigger, query: &str) -> &'static str {
        match trigger {
            Trigger::At if query.is_empty() => "Jobs, features, design and artifacts",
            Trigger::At => crate::job_view::offer::AT_LABEL,
            Trigger::Hash => "Tag an issue or pull request",
        }
    }

    /// `features` are those of the project the sheet's repository is in: a feature whose title, area or slug holds the query.
    /// `design` is the repository's design catalogue and `artifacts` those of the project's Jobs, each read as the Job box reads them.
    pub fn rows(&self, trigger: Trigger, query: &str, features: &[super::story::FeatureChoice], design: &[crate::job_view::offer::Designed], artifacts: &[ipc::ProjectArtifact]) -> Vec<Row> {
        let needle = query.to_lowercase();
        match trigger {
            Trigger::At => {
                let jobs = self.jobs.iter().filter(|one| one.title.to_lowercase().contains(&needle)).map(|one| Row {
                    glyph: Glyph::Job,
                    name: one.title.clone(),
                    says: None,
                    standing: None,
                    insert: format!("@{} ", one.title).into(),
                    feature: None,
                    tag: None,
                });
                let featured = features
                    .iter()
                    .filter(|one| one.kind == super::story::Kind::Feature)
                    .filter(|one| [&one.title, &one.area, &one.slug].iter().any(|text| text.to_lowercase().contains(&needle)))
                    .take(FEATURE_ROWS)
                    .map(|one| Row {
                        glyph: Glyph::Feature,
                        name: one.title.clone(),
                        says: Some(one.area.clone()).filter(|area| !area.is_empty()),
                        standing: None,
                        insert: format!("@{} ", one.title).into(),
                        feature: Some(one.slug.clone()),
                        tag: None,
                    });
                let files = self
                    .files
                    .iter()
                    .filter(|_| !needle.is_empty())
                    .filter(|path| path.to_lowercase().contains(&needle))
                    .take(FILE_ROWS)
                    .map(|path| Row {
                        glyph: Glyph::File,
                        name: path.clone(),
                        says: None,
                        standing: None,
                        insert: format!("@{path} ").into(),
                        feature: None,
                        tag: None,
                    });
                // The design entries and the artifacts, as the Job box lists them, the artifact's Job at the row's right.
                let tagged = crate::job_view::offer::at_rows(&[], &[], design, artifacts, Vec::new(), query).into_iter().filter_map(|row| {
                    let crate::job_view::offer::Pick::Tag { kind, id, title, url } = row.pick else { return None };
                    let glyph = match kind {
                        ipc::TagKind::Artifact => match crate::job_view::offer::artifact_form(id.split_once('/').map_or("", |(_, id)| id)) {
                            ipc::ArtifactForm::Sketch => Glyph::Sketch,
                            ipc::ArtifactForm::Draft => Glyph::Draft,
                            ipc::ArtifactForm::Page => Glyph::Page,
                            ipc::ArtifactForm::Doc => Glyph::Doc,
                        },
                        _ => Glyph::Design,
                    };
                    Some(Row {
                        glyph,
                        name: row.name.into(),
                        says: Some(row.says.into()),
                        standing: row.project.map(Into::into),
                        insert: format!("@{title} ").into(),
                        feature: None,
                        tag: Some(ipc::SessionTag { kind, id, title, url }),
                    })
                });
                jobs.chain(featured).chain(tagged).chain(files).collect()
            }
            Trigger::Hash => {
                let numbered = !needle.is_empty() && needle.chars().all(|ch| ch.is_ascii_digit());
                let mut rows: Vec<&Ticket> = self
                    .tickets
                    .iter()
                    .filter(|one| {
                        if needle.is_empty() {
                            true
                        } else if numbered {
                            one.id.chars().all(|ch| ch.is_ascii_digit()) && one.id.starts_with(&needle)
                        } else {
                            !one.id.chars().all(|ch| ch.is_ascii_digit()) && one.reference.to_lowercase().starts_with(&needle)
                        }
                    })
                    .collect();
                // Numbers first, by descending id, then keys.
                rows.sort_by(|a, b| {
                    let (a_num, b_num) = (a.id.parse::<u64>().ok(), b.id.parse::<u64>().ok());
                    match (a_num, b_num) {
                        (Some(a), Some(b)) => b.cmp(&a),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => a.reference.cmp(&b.reference),
                    }
                });
                rows.into_iter()
                    .take(NUMBERED_ROWS)
                    .map(|one| Row {
                        glyph: one.glyph,
                        name: one.reference.clone(),
                        says: Some(one.title.clone()),
                        standing: one.standing.clone(),
                        insert: format!("{} {} ", one.reference, one.title).into(),
                        feature: None,
                        tag: None,
                    })
                    .collect()
            }
        }
    }
}

/// The model and effort lists, and what `Auto` stands for.
#[derive(Clone, Debug)]
pub struct Tuning {
    pub default_model: Option<SharedString>,
    pub models: Vec<SharedString>,
    pub efforts: Vec<SharedString>,
}

/// Everything the sheet is drawn from.
#[derive(Clone, Debug)]
pub struct Face {
    /// Whether the window is connected to Fleet; off, everything is disabled.
    pub connected: bool,
    /// Chips in the order they are shown, the first nine keyed.
    pub chips: Vec<Chip>,
    /// Repositories past the ninth, under More.
    pub more: Vec<Chip>,
    /// What the words name, or the rail's repository, before a hand has picked.
    pub reading: Reading,
    pub tuning: Tuning,
    /// Whether the queue for later is served.
    pub queue: bool,
    pub mentions: Mentions,
    /// The sentence a brief that waits on a Job reads as, once a read stands.
    pub wait: Option<Wait>,
    /// What a start was refused with, in Fleet's sentence.
    pub refused: Option<SharedString>,
}

impl Face {
    /// The name of the chip the request goes to.
    pub fn chosen(&self) -> Option<&Chip> {
        self.chips.iter().chain(&self.more).find(|chip| chip.mark == Mark::Chosen)
    }

    /// A sheet opened again: nothing chosen by hand or read from earlier words stands. A scoped rail does.
    pub fn fresh(&mut self) {
        if self.reading == Reading::Scoped {
            return;
        }
        for chip in self.chips.iter_mut().chain(self.more.iter_mut()) {
            chip.mark = Mark::Plain;
        }
        self.reading = Reading::Idle;
    }

    /// The row chosen by hand, by its [`Chip::id`]: it is `Chosen`, and the rest are not. The read one stays marked.
    pub fn pick(&mut self, id: &str) {
        for chip in self.chips.iter_mut().chain(self.more.iter_mut()) {
            if chip.mark == Mark::Chosen {
                chip.mark = Mark::Plain;
            }
            if chip.id() == id {
                chip.mark = Mark::Chosen;
            }
        }
        self.reading = Reading::Picked;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatch::story::{FeatureChoice, Kind as Choice};

    fn choice(title: &str, area: &str, slug: &str, kind: Choice) -> FeatureChoice {
        FeatureChoice { title: title.to_string().into(), area: area.to_string().into(), summary: SharedString::default(), slug: slug.to_string().into(), kind }
    }

    #[test]
    fn a_bare_at_lists_features_after_jobs() {
        let mentions = Mentions {
            jobs: vec![Offered { id: "job-1".into(), title: "Catalog the library".into() }],
            files: vec!["docs/feature-catalog.md".into()],
            tickets: Vec::new(),
        };
        let features = [choice("Feature catalog", "Library", "feature-catalog", Choice::Feature), choice("Library", "", "library", Choice::Area)];
        let rows = mentions.rows(Trigger::At, "", &features, &[], &[]);
        let listed: Vec<(Glyph, &str, Option<&str>)> = rows.iter().map(|row| (row.glyph, row.name.as_ref(), row.feature.as_deref())).collect();
        assert_eq!(listed, [(Glyph::Job, "Catalog the library", None), (Glyph::Feature, "Feature catalog", Some("feature-catalog"))], "Jobs, then the features, and no area or file");
        assert_eq!(rows[1].insert.as_ref(), "@Feature catalog ");
        assert_eq!(rows[1].says.as_deref(), Some("Library"), "the feature names its area");
    }

    #[test]
    fn the_at_menu_is_labelled_for_jobs_and_features_until_something_is_typed() {
        assert_eq!(Mentions::label(Trigger::At, ""), "Jobs, features, design and artifacts");
        assert_eq!(Mentions::label(Trigger::At, "fe"), "Tag a Job, a feature, a design entry, an artifact or a file");
    }
}
