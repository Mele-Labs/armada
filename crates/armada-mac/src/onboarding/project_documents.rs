//! The local page fixture models pages and blocks with the shared document format.

use std::collections::BTreeMap;

use armada_mac_home::PageId;
use gpui::prelude::*;
use gpui_component::input::Textarea;
use ipc::blocks::{markdown, Block, BlockBody, BlockDocument};

use super::{
    div, labelled, words, Button, Context, Div, Entity, Focusable, Onboarding, Role, Route,
    TextareaState, Window,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Key {
    Fixture(PageId),
    Local(u64),
}

struct Draft {
    block: String,
    input: Entity<TextareaState>,
    invalid: bool,
}

#[derive(Default)]
pub(super) struct Documents {
    pages: BTreeMap<Key, BlockDocument>,
    drafts: BTreeMap<Key, Draft>,
    next_id: u64,
}

impl Documents {
    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn fixture(page: PageId) -> BlockDocument {
        let (title, note) = Onboarding::page_words(page);
        BlockDocument {
            title: words::get(title).to_owned(),
            kind: "page".to_owned(),
            theme: Default::default(),
            changes: Vec::new(),
            blocks: markdown::blocks_of(words::get(note)),
        }
    }

    fn document_mut(&mut self, key: Key) -> Option<&mut BlockDocument> {
        match key {
            Key::Fixture(page) => {
                Some(self.pages.entry(key).or_insert_with(|| Self::fixture(page)))
            }
            Key::Local(_) => self.pages.get_mut(&key),
        }
    }
}

impl Onboarding {
    pub(super) fn project_documents_panel(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(self.look.length("item-gap"))
            .child(self.action(
                "workspace_pages.create",
                true,
                false,
                cx,
                Self::create_document,
            ))
            .children(
                self.project_documents
                    .pages
                    .iter()
                    .filter_map(|(key, document)| {
                        let Key::Local(id) = *key else { return None };
                        Some(
                            Button::new(("project.page", id))
                                .label(document.title.clone())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.go(Route::LocalPage(id), window, cx)
                                })),
                        )
                    }),
            )
    }

    pub(super) fn create_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.project_documents.new_id();
        let key = Key::Local(id);
        self.project_documents.pages.insert(
            key,
            BlockDocument {
                title: words::get("workspace_pages.new_page").to_owned(),
                kind: "page".to_owned(),
                theme: Default::default(),
                changes: Vec::new(),
                blocks: Vec::new(),
            },
        );
        self.go(Route::LocalPage(id), window, cx);
        self.add_document_block(key, window, cx);
    }

    fn add_document_block(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        let id = format!("local-{}", self.project_documents.new_id());
        if self.project_documents.drafts.contains_key(&key) {
            return;
        }
        let Some(document) = self.project_documents.document_mut(key) else {
            return;
        };
        if document.blocks.len() >= ipc::blocks::MOST_BLOCKS {
            return;
        }
        document.blocks.push(Block {
            id: Some(id.clone()),
            span: None,
            row_span: None,
            surface: None,
            tone: None,
            body: BlockBody::Markdown {
                text: String::new(),
            },
        });
        self.edit_document_block(key, id, String::new(), window, cx);
    }

    fn edit_document_block(
        &mut self,
        key: Key,
        block: String,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .default_value(text)
                .placeholder(words::get("workspace_pages.block_placeholder"))
        });
        input.read(cx).focus_handle(cx).focus(window, cx);
        self.project_documents.drafts.insert(
            key,
            Draft {
                block,
                input,
                invalid: false,
            },
        );
        cx.notify();
    }

    fn save_document_block(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut draft) = self.project_documents.drafts.remove(&key) else {
            return;
        };
        let text = draft.input.read(cx).value().to_string();
        let Some(document) = self.project_documents.document_mut(key) else {
            return;
        };
        let mut candidate = document.clone();
        let Some(block) = candidate
            .blocks
            .iter_mut()
            .find(|block| block.id.as_ref() == Some(&draft.block))
        else {
            return;
        };
        block.body = BlockBody::Markdown { text };
        let valid = serde_json::to_value(candidate)
            .ok()
            .and_then(|value| ipc::blocks::read_document(value).ok());
        let Some(valid) = valid else {
            draft.invalid = true;
            self.project_documents.drafts.insert(key, draft);
            cx.notify();
            return;
        };
        *document = valid;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn document_page(&self, key: Key, cx: &mut Context<Self>) -> Div {
        let fixture = match key {
            Key::Fixture(page) => Some(Documents::fixture(page)),
            Key::Local(_) => None,
        };
        let Some(document) = self.project_documents.pages.get(&key).or(fixture.as_ref()) else {
            return self.card().child(words::get("workspace_pages.missing"));
        };
        let draft = self.project_documents.drafts.get(&key);
        self.card()
            .child(self.action(
                "workspace_pages.add_block",
                draft.is_none(),
                true,
                cx,
                move |this, window, cx| this.add_document_block(key, window, cx),
            ))
            .children(
                document
                    .blocks
                    .iter()
                    .enumerate()
                    .filter_map(|(index, block)| {
                        let id = block.id.as_ref()?.clone();
                        let text = markdown::block_markdown(&block.body)?;
                        let editing = draft.filter(|draft| draft.block == id);
                        if let Some(draft) = editing {
                            return Some(
                                crate::chartroom::list_row(&self.look)
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .when(draft.invalid, |field| {
                                                field.child(words::get(
                                                    "workspace_pages.invalid_block",
                                                ))
                                            })
                                            .child(labelled(
                                                div()
                                                    .id("page.block.editor")
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(
                                                        Textarea::new(&draft.input).h(self
                                                            .look
                                                            .length("report-note-height")),
                                                    ),
                                                Role::TextInput,
                                                words::get("workspace_pages.edit_block"),
                                            )),
                                    )
                                    .child(self.action(
                                        "workspace_pages.save_block",
                                        true,
                                        true,
                                        cx,
                                        move |this, window, cx| {
                                            this.save_document_block(key, window, cx)
                                        },
                                    )),
                            );
                        }
                        let preview = markdown::blocks_of(&text);
                        let rendered = preview.iter().filter_map(|part| match &part.body {
                            BlockBody::Heading { text, .. } => Some(
                                div()
                                    .font_weight(self.look.weight("title-weight"))
                                    .child(text.clone()),
                            ),
                            BlockBody::Prose { text, .. } => Some(div().child(text.clone())),
                            BlockBody::Code { text, .. } => {
                                Some(div().font_family("Fragment Mono").child(text.clone()))
                            }
                            BlockBody::List { items, ordered } => {
                                Some(div().flex().flex_col().children(
                                    items.iter().enumerate().map(|(index, text)| {
                                        let marker = if *ordered {
                                            format!("{}.", index + 1)
                                        } else {
                                            "•".to_owned()
                                        };
                                        div()
                                            .flex()
                                            .gap(self.look.length("caption-gap"))
                                            .child(marker)
                                            .child(text.clone())
                                    }),
                                ))
                            }
                            BlockBody::Quote { text, .. } => Some(
                                div()
                                    .border_l(self.look.length("hairline"))
                                    .border_color(self.look.color("outline-variant"))
                                    .pl(self.look.length("item-gap"))
                                    .child(text.clone()),
                            ),
                            other => markdown::block_markdown(other).map(|text| div().child(text)),
                        });
                        Some(
                            crate::chartroom::list_row(&self.look)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .children(rendered),
                                )
                                .child(self.action(
                                    "home_blocks.earlier",
                                    index > 0 && draft.is_none(),
                                    false,
                                    cx,
                                    move |this, _, cx| {
                                        if let Some(document) =
                                            this.project_documents.document_mut(key)
                                        {
                                            document.blocks.swap(index, index - 1);
                                            cx.notify();
                                        }
                                    },
                                ))
                                .child(self.action(
                                    "home_blocks.later",
                                    index + 1 < document.blocks.len() && draft.is_none(),
                                    false,
                                    cx,
                                    move |this, _, cx| {
                                        if let Some(document) =
                                            this.project_documents.document_mut(key)
                                        {
                                            document.blocks.swap(index, index + 1);
                                            cx.notify();
                                        }
                                    },
                                ))
                                .child(self.action(
                                    "workspace_pages.edit_block",
                                    draft.is_none(),
                                    false,
                                    cx,
                                    move |this, window, cx| {
                                        this.edit_document_block(
                                            key,
                                            id.clone(),
                                            text.clone(),
                                            window,
                                            cx,
                                        )
                                    },
                                )),
                        )
                    }),
            )
    }
}
