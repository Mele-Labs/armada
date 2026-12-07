//! Sample data from the crew design. Sender indices refer to the ordered crew strip.
pub struct CrewMember {
    pub name: &'static str,
    pub status: &'static str,
    pub working: bool,
}

pub struct Message {
    pub sender: Option<usize>,
    pub body: MessageBody,
}

pub enum MessageBody {
    Text(String),
    Artifact(ThreadArtifact),
}

/// Inline fixture content. The title belongs to the hover controls.
pub struct ThreadArtifact {
    pub title: &'static str,
    pub diagram: &'static str,
}

pub struct Voyage {
    pub title: &'static str,
    pub crew: Vec<CrewMember>,
    pub messages: Vec<Message>,
}

impl Voyage {
    pub fn sample() -> Self {
        let crew = [
            ("First mate", "Ordering Voyages", true),
            ("Navigator", "Planning Pacing", true),
            ("Bosun", "Reviewing item 2", true),
            ("Carpenter", "Wakes at 18:00", false),
            ("Lookout", "Wakes on a Signal", false),
            ("Surveyor", "UAT signed off", false),
            ("Quartermaster", "Setup current", false),
        ].into_iter().map(|(name, status, working)| CrewMember { name, status, working }).collect();
        let mut messages: Vec<_> = [
            (Some(1), "Pacing plan is ready. Bosun, can you check item 2 before I hand it to the Carpenter?"),
            (Some(2), "Item 2 fails the slot cap. Sending it back with the line that breaks."),
            (Some(1), "Fixed. Cap is four per post now."),
            (Some(2), "Passes. Carpenter, it’s yours."),
            (None, "Ship the cap first, the rest can wait."),
        ].into_iter().map(|(sender, body)| Message { sender, body: MessageBody::Text(body.to_owned()) }).collect();
        messages.insert(3, Message {
            sender: Some(1),
            body: MessageBody::Artifact(ThreadArtifact {
                title: "File viewer dependencies",
                diagram: "Read and save
↓
Files pane + Tool-call tabs
↓
Pressable paths",
            }),
        });
        Self { title: "File viewer", crew, messages }
    }
}
