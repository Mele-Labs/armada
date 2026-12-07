//! The Voyage data a page reads, independent of the window that displays it.

#[derive(Clone, Debug)]
pub struct Message {
    pub author: String,
    pub body: String,
}

#[derive(Clone, Debug)]
pub struct Voyage {
    pub title: String,
    pub messages: Vec<Message>,
}

impl Voyage {
    pub fn sample() -> Self {
        Self {
            title: "Mac Voyage Sample".into(),
            messages: vec![Message {
                author: "Armada Way of Working".into(),
                body: "Measure a leaf page edit and a shared kit edit.".into(),
            }],
        }
    }
}
