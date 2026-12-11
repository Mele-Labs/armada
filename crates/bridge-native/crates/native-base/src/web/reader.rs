//! What the reader asks of a page it shows: its headings for the contents, the words he selected for a comment, a scroll to
//! a block or to words he marked, and the marks on the passages its threads are on, each with its badge. **The page is told
//! nothing**: each ask is `reader.js` evaluated in the finder's content world (`ask` on the web page), and each answer is a
//! small plain value read and bounded here. The marks are spans of the reader's own, which it takes out before it draws them
//! again. A press on a mark or its badge is heard by `PRESSES`, run in the kit's world, the one world that may post.

use gpui::AssetSource;
use serde::{Deserialize, Serialize};

const SOURCE: &str = include_str!("reader.js");

/// The thread a mark of the comment he is writing names.
pub const NEW: &str = "new";

/// Heard in the kit's world, where the page's handler is: a press of his on a mark or its badge, with no words selected,
/// posted as `{"margin": thread}` (`pressed_of` reads it). A press the page's own script makes is not his, and posts nothing;
/// a walk's, made through the kit's `armadaHostPress`, counts as his, as the kit counts it. Words he selects are posted as
/// `{"selected": {at, picked}}` once he lets go of them, and `{"selected": null}` once they are gone or the page scrolls; a
/// press on the Comment button over them posts `{"comment": true}`, and keeps them selected (`posted_of` reads both).
const PRESSES: &str = r#"(function () {
  if (globalThis.armadaMarksHeard) return;
  globalThis.armadaMarksHeard = true;
  const NAMES = ["data-armada-badge", "data-armada-mark", "data-armada-struck", "data-armada-added"];
  const post = (said) => window.webkit.messageHandlers.armada.postMessage(said);
  const onButton = (event) => {
    const target = event.target instanceof Element ? event.target : event.target && event.target.parentElement;
    return !!(target && target.closest("[data-armada-comment]"));
  };
  let told = false;
  const tell = () => {
    const said = JSON.parse(ArmadaReader.selected());
    if (!said && !told) return;
    told = !!said;
    post({ selected: said });
  };
  document.addEventListener("mousedown", (event) => {
    if (onButton(event)) event.preventDefault();
  }, true);
  document.addEventListener("mouseup", (event) => {
    if (event.isTrusted && !onButton(event)) setTimeout(tell, 0);
  }, true);
  document.addEventListener("keyup", (event) => {
    if (event.isTrusted && event.shiftKey) tell();
  }, true);
  document.addEventListener("selectionchange", () => {
    const now = getSelection();
    if (told && (!now || now.isCollapsed)) tell();
  });
  window.addEventListener("scroll", () => {
    if (!told) return;
    told = false;
    post({ selected: null });
  }, { capture: true, passive: true });
  // The button lit while the pointer is over it, and Bridge told, so the window's cursor is the hand there.
  let over = null;
  const point = (button) => {
    if (button === over) return;
    if (over) over.style.setProperty("background", "var(--bg-overlay)");
    if (button) button.style.setProperty("background", "var(--bg-hover)");
    over = button;
    post({ over: !!button });
  };
  document.addEventListener("mouseover", (event) => {
    const target = event.target instanceof Element ? event.target : event.target && event.target.parentElement;
    point((target && target.closest("[data-armada-comment]")) || null);
  }, true);
  document.addEventListener("mouseout", (event) => {
    if (!event.relatedTarget) point(null);
  }, true);
  let hostPressing = false;
  const host = globalThis.armadaHostPress;
  if (typeof host === "function") {
    globalThis.armadaHostPress = (element) => {
      hostPressing = true;
      try {
        host(element);
      } finally {
        hostPressing = false;
      }
    };
  }
  document.addEventListener("click", (event) => {
    if (!event.isTrusted && !hostPressing) return;
    if (onButton(event)) {
      event.preventDefault();
      told = false;
      post({ comment: true });
      return;
    }
    const picked = getSelection();
    if (picked && !picked.isCollapsed) return;
    const target = event.target instanceof Element ? event.target : event.target && event.target.parentElement;
    const el = target && target.closest(NAMES.map((name) => "[" + name + "]").join(","));
    if (!el) return;
    const thread = NAMES.map((name) => el.getAttribute(name)).find((one) => one);
    if (!thread) return;
    event.preventDefault();
    post({ margin: thread });
  }, true);
})();"#;

/// What is told to the kit's world once the page loads: the reader, which reads his selection there too, and `PRESSES`.
pub fn presses() -> String {
    format!("{SOURCE}\n{PRESSES}")
}

/// One heading of the page, in the order the page holds them.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Head {
    pub level: u8,
    pub text: String,
    /// The block it is, `b3`.
    pub block: String,
}

/// The words he selected, the block they start in and the `h2` that block stands under. Empty words: nothing was selected,
/// and the block is the one at the top of the view.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Picked {
    #[serde(default)]
    pub quote: String,
    #[serde(default)]
    pub block: String,
    #[serde(default)]
    pub section: String,
}

/// One mark of the margin in the page: a thread's passage, or the edit it suggests, struck and added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Mark {
    pub thread: String,
    pub quote: String,
    pub block: String,
    /// The thread he is on, marked stronger.
    pub on: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub struck: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added: Option<String>,
    /// The messages the thread holds, which its badge counts.
    pub count: usize,
    /// One of them is held: the passage is outlined dashed in place of its tint, and its badge says held.
    pub held: bool,
}

/// Where a passage stands in the page's view, in points from its top left: the panel opens under it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub left: f64,
    pub top: f64,
    pub bottom: f64,
}

/// Words he selected in the page, and where they end in its view: the Comment button stands over that end.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Selected {
    pub at: Spot,
    pub picked: Picked,
}

/// What the page posted of his selection, read by `posted_of`.
#[derive(Clone, Debug, PartialEq)]
pub enum Posted {
    /// Words he let go of, or None where they are gone or the page scrolled.
    Selected(Option<Selected>),
    /// He pressed the Comment button.
    Comment,
    /// The pointer came over the Comment button, or left it.
    Over(bool),
}

#[derive(Deserialize)]
struct Pressed {
    margin: String,
}

/// Where he is in the page: the first block in view, by its words and its place, and how far it stands from the top.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub top: f64,
    #[serde(default)]
    pub y: f64,
}

#[derive(Deserialize)]
struct Words {
    #[serde(default)]
    heads: Vec<Head>,
}

fn ask(call: &str) -> String {
    format!("{SOURCE}\n{call}")
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
}

/// The script that lists the page's headings, after hiding a leading `h1` that says `title`, which the head says already.
pub fn words(title: &str) -> String {
    ask(&format!("ArmadaReader.words({})", quoted(title)))
}

/// The script that reads his selection.
pub fn selection() -> String {
    ask("ArmadaReader.selection()")
}

/// The script that scrolls block `block` to the top of the view.
pub fn go(block: &str) -> String {
    ask(&format!("ArmadaReader.go({})", quoted(block)))
}

/// The script that selects the words he marked and scrolls to them.
pub fn show(quote: &str, block: &str) -> String {
    ask(&format!("ArmadaReader.show({}, {})", quoted(quote), quoted(block)))
}

/// The registry's message glyph, which a badge and the Comment button draw.
fn message_glyph() -> String {
    crate::assets::Assets.load(&crate::assets::icon_path("message-square")).ok().flatten().map(|svg| String::from_utf8_lossy(&svg).into_owned()).unwrap_or_default()
}

/// The script that draws the marks again, each badge with the registry's message glyph: the ones it drew before go first.
pub fn mark(marks: &[Mark]) -> String {
    ask(&format!("ArmadaReader.mark({}, {})", serde_json::to_string(marks).unwrap_or_else(|_| "[]".into()), quoted(&message_glyph())))
}

/// The script that puts the Comment button over the end of his selection at `at`, or takes it away.
pub fn toolbar(at: Option<&Spot>) -> String {
    ask(&format!("ArmadaReader.toolbar({}, {})", serde_json::to_string(&at).unwrap_or_else(|_| "null".into()), quoted(&message_glyph())))
}

/// What `PRESSES` posted of his selection or the Comment button. `None`: the post is something else.
pub fn posted_of(posted: &str) -> Option<Posted> {
    let said: serde_json::Value = ipc::decode("selection posted", posted.as_bytes()).ok()?;
    let said = said.as_object()?;
    if said.get("comment") == Some(&serde_json::Value::Bool(true)) {
        return Some(Posted::Comment);
    }
    if let Some(over) = said.get("over").and_then(serde_json::Value::as_bool) {
        return Some(Posted::Over(over));
    }
    let selected = said.get("selected")?;
    let Ok(Some(one)) = ipc::decode::<Option<Selected>>("Selected", selected.to_string().as_bytes()) else { return Some(Posted::Selected(None)) };
    let fine = one.at.left.is_finite() && one.at.top.is_finite() && one.at.bottom.is_finite() && !one.picked.quote.trim().is_empty();
    Some(Posted::Selected(fine.then(|| Selected { picked: Picked { quote: one.picked.quote.chars().take(2000).collect(), ..one.picked }, ..one })))
}

/// The script that brings a thread's passage into view, near the top so the panel under it has room, and answers where it
/// stands (`spot_of`).
pub fn spot(thread: &str, quote: &str, block: &str) -> String {
    ask(&format!("ArmadaReader.spot({}, {}, {})", quoted(thread), quoted(quote), quoted(block)))
}

/// Where a passage stands, as an answer reads it. `None`: the page holds it nowhere.
pub fn spot_of(answer: Option<&str>) -> Option<Spot> {
    let spot: Spot = ipc::decode("passage spot", answer?.as_bytes()).ok()?;
    (spot.left.is_finite() && spot.top.is_finite() && spot.bottom.is_finite()).then_some(spot)
}

/// The thread of a mark he pressed, from what `PRESSES` posted. `None`: the post is the kit's, or nothing of this.
pub fn pressed_of(posted: &str) -> Option<String> {
    let pressed: Pressed = ipc::decode("mark pressed", posted.as_bytes()).ok()?;
    let thread: String = pressed.margin.chars().take(200).collect();
    (!thread.is_empty()).then_some(thread)
}

/// The script that reads where he is in the page.
pub fn place() -> String {
    ask("ArmadaReader.place()")
}

/// The script that puts the page back at `place`.
pub fn restore(place: &Place) -> String {
    ask(&format!("ArmadaReader.restore({})", serde_json::to_string(place).unwrap_or_else(|_| "null".into())))
}

/// Where he is, as an answer reads it, the words cut to 120 characters.
pub fn place_of(answer: Option<&str>) -> Option<Place> {
    let place: Place = ipc::decode("page place", answer?.as_bytes()).ok()?;
    (place.top.is_finite() && place.y.is_finite()).then(|| Place { text: place.text.chars().take(120).collect(), ..place })
}

/// The headings an answer lists. At most 200, each cut to 200 characters: a page is a Job's own and may hold anything.
pub fn heads_of(answer: Option<&str>) -> Vec<Head> {
    let Some(answer) = answer else { return Vec::new() };
    let Ok(words) = ipc::decode::<Words>("page headings", answer.as_bytes()) else { return Vec::new() };
    words
        .heads
        .into_iter()
        .filter(|head| (1..=6).contains(&head.level) && !head.text.is_empty())
        .take(200)
        .map(|head| Head { text: head.text.chars().take(200).collect(), ..head })
        .collect()
}

/// His selection as an answer reads it, the words cut to 2000 characters.
pub fn picked_of(answer: Option<&str>) -> Option<Picked> {
    let picked: Picked = ipc::decode("page selection", answer?.as_bytes()).ok()?;
    Some(Picked { quote: picked.quote.chars().take(2000).collect(), ..picked })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_headings_are_read_in_order_and_what_is_not_one_is_dropped() {
        let answer = r#"{"heads":[{"level":1,"text":"Stale branch design","block":"b0"},{"level":2,"text":"","block":"b2"},{"level":9,"text":"x","block":"b3"},{"level":2,"text":"Stale branches","block":"b4"}]}"#;
        let heads = heads_of(Some(answer));
        assert_eq!(heads.iter().map(|head| (head.level, head.text.as_str(), head.block.as_str())).collect::<Vec<_>>(), [(1, "Stale branch design", "b0"), (2, "Stale branches", "b4")]);
        assert!(heads_of(None).is_empty() && heads_of(Some("null")).is_empty() && heads_of(Some("not json")).is_empty());
    }

    #[test]
    fn a_selection_is_words_and_a_block_and_none_reads_as_none() {
        assert_eq!(picked_of(Some(r#"{"quote":"four branches","block":"b1","section":"Stale branches"}"#)), Some(Picked { quote: "four branches".into(), block: "b1".into(), section: "Stale branches".into() }));
        assert_eq!(picked_of(Some(r#"{"quote":"","block":"b7"}"#)).map(|one| one.quote), Some(String::new()));
        assert_eq!(picked_of(Some("null")), None);
        assert_eq!(picked_of(None), None);
    }

    #[test]
    fn the_headings_call_carries_the_title_so_a_leading_h1_that_repeats_it_can_be_hidden() {
        assert!(words("Stale branch design").ends_with(r#"ArmadaReader.words("Stale branch design")"#));
        let source = include_str!("reader.js");
        assert!(source.contains("first.tagName === \"H1\"") && source.contains("toLowerCase()"), "the title is matched trimmed and case-insensitive");
    }

    #[test]
    fn a_call_carries_its_words_as_json_so_a_quote_cannot_end_the_script() {
        let script = show("say \"hi\"\n</script>", "b2");
        assert!(script.ends_with(r#"ArmadaReader.show("say \"hi\"\n</script>", "b2")"#), "{script}");
        assert!(go("b3").ends_with(r#"ArmadaReader.go("b3")"#));
    }

    #[test]
    fn the_marks_carry_each_thread_and_a_suggestion_as_json() {
        let marks = [
            Mark { thread: "m1".into(), quote: "wait until \"9:00\"".into(), block: "b16".into(), on: true, struck: None, added: None, count: 2, held: false },
            Mark { thread: "m2".into(), quote: "A failed check".into(), block: "b17".into(), on: false, struck: Some("A failed check still interrupts.".into()), added: Some("One on main interrupts.".into()), count: 3, held: false },
            Mark { thread: "m3".into(), quote: "The sound".into(), block: "b18".into(), on: false, struck: None, added: None, count: 1, held: true },
        ];
        let script = mark(&marks);
        assert!(script.contains(r#"ArmadaReader.mark([{"thread":"m1","quote":"wait until \"9:00\"","block":"b16","on":true,"count":2,"held":false},{"thread":"m2","quote":"A failed check","block":"b17","on":false,"struck":"A failed check still interrupts.","added":"One on main interrupts.","count":3,"held":false},{"thread":"m3","quote":"The sound","block":"b18","on":false,"count":1,"held":true}], "<svg"#), "{script}");
        assert!(mark(&[]).contains("ArmadaReader.mark([], \"<svg"), "each badge draws the registry's message glyph");
        assert!(spot("m1", "wait", "b2").ends_with(r#"ArmadaReader.spot("m1", "wait", "b2")"#));
        let source = include_str!("reader.js");
        assert!(source.contains("data-armada-mark") && source.contains("data-armada-struck") && source.contains("data-armada-added") && source.contains("data-armada-badge"), "the marks are the reader's own spans");
    }

    #[test]
    fn a_spot_reads_where_the_passage_stands_and_a_press_names_its_thread() {
        assert_eq!(spot_of(Some(r#"{"left":40,"top":120.5,"bottom":141}"#)), Some(Spot { left: 40., top: 120.5, bottom: 141. }));
        assert_eq!(spot_of(Some("null")), None);
        assert_eq!(spot_of(None), None);
        assert_eq!(pressed_of(r#"{"margin":"m3"}"#).as_deref(), Some("m3"));
        assert_eq!(pressed_of(r#"{"margin":""}"#), None);
        assert_eq!(pressed_of(r#"{"version":1,"message":{"type":"press"}}"#), None);
        assert!(PRESSES.contains("event.isTrusted") && PRESSES.contains("messageHandlers.armada"), "only his own press posts");
    }

    #[test]
    fn his_selection_and_a_press_on_comment_are_read_from_what_the_page_posts() {
        let posted = r#"{"selected":{"at":{"left":310.5,"top":96,"bottom":114},"picked":{"quote":"Weekends could be quiet all day","block":"b7","section":"What you'd see"}}}"#;
        let picked = Picked { quote: "Weekends could be quiet all day".into(), block: "b7".into(), section: "What you'd see".into() };
        assert_eq!(posted_of(posted), Some(Posted::Selected(Some(Selected { at: Spot { left: 310.5, top: 96., bottom: 114. }, picked }))));
        assert_eq!(posted_of(r#"{"selected":null}"#), Some(Posted::Selected(None)));
        assert_eq!(posted_of(r#"{"selected":{"at":{"left":1,"top":2,"bottom":3},"picked":{"quote":"  "}}}"#), Some(Posted::Selected(None)), "no words is no selection");
        assert_eq!(posted_of(r#"{"comment":true}"#), Some(Posted::Comment));
        assert_eq!(posted_of(r#"{"over":true}"#), Some(Posted::Over(true)), "the pointer came over the button");
        assert_eq!(posted_of(r#"{"over":false}"#), Some(Posted::Over(false)));
        assert_eq!(posted_of(r#"{"margin":"m3"}"#), None, "a press on a mark is not his selection");
        assert_eq!(posted_of("not json"), None);
    }

    #[test]
    fn the_comment_button_is_drawn_at_the_end_of_his_selection_and_taken_away() {
        let at = Spot { left: 310.5, top: 96., bottom: 114. };
        assert!(toolbar(Some(&at)).contains(r#"ArmadaReader.toolbar({"left":310.5,"top":96.0,"bottom":114.0}, "<svg"#), "it draws the registry's message glyph");
        assert!(toolbar(None).contains("ArmadaReader.toolbar(null, "));
        let source = include_str!("reader.js");
        assert!(source.contains(r#"setAttribute("title", "Comment, N")"#) && source.contains(r#"setAttribute("aria-label", "Comment")"#), "the button names itself and its key");
        let heard = presses();
        assert!(heard.starts_with(SOURCE) && heard.contains("ArmadaReader.selected()"), "the kit's world reads the selection with the reader's own code");
        assert!(PRESSES.contains("post({ comment: true })") && PRESSES.contains("post({ selected: null })"), "{PRESSES}");
        assert!(PRESSES.contains(r#""var(--bg-hover)""#) && PRESSES.contains("post({ over: !!button })"), "the button lights under the pointer, and Bridge shows the hand");
    }

    #[test]
    fn a_place_is_read_back_into_the_page_it_came_from() {
        let place = place_of(Some(r#"{"text":"How it works","at":15,"top":-42.5,"y":900}"#)).expect("a place reads");
        assert_eq!(place, Place { text: "How it works".into(), at: 15, top: -42.5, y: 900. });
        assert!(restore(&place).ends_with(r#"ArmadaReader.restore({"text":"How it works","at":15,"top":-42.5,"y":900.0})"#), "{}", restore(&place));
        assert_eq!(place_of(Some("null")), None);
        assert_eq!(place_of(None), None);
    }
}
