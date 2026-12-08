"""Import and export the spec-backed Voyage row fixture."""
import json
import sys
from html import escape
from html.parser import HTMLParser
from pathlib import Path


class VoyageRow(HTMLParser):
    def __init__(self):
        super().__init__()
        self.spec = {"parts": {}, "slots": {}, "focus": []}
        self.slot = None
        self.part = None

    def handle_starttag(self, tag, attributes):
        attrs = dict(attributes)
        if tag == "article":
            self.spec.update(
                spec_version=int(attrs["data-version"]),
                kind=attrs["data-kind"],
                instance_id=attrs["data-instance"],
                tokens={"background": attrs["data-background"]},
                label=attrs["aria-label"],
            )
        if "data-slot" in attrs:
            self.slot = attrs["data-slot"]
            self.spec["slots"][self.slot] = {
                "accepts": [attrs["data-accepts"]], "children": [],
            }
        if "data-part" in attrs:
            self.part = attrs["data-part"]
            part = {"text": "", "role": {"span": "text", "button": "button"}[tag]}
            if tag == "button":
                part.update(
                    kind=attrs["data-kind"],
                    instance_id=attrs["data-instance"],
                    operation=attrs["data-operation"],
                    keys=[attrs["data-key"]],
                    label=attrs["aria-label"],
                )
                self.spec["slots"][self.slot]["children"].append(part["instance_id"])
                self.spec["focus"].append(self.part)
            self.spec["parts"][self.part] = part

    def handle_data(self, text):
        if self.part:
            self.spec["parts"][self.part]["text"] += text

    def handle_endtag(self, tag):
        if tag in ("span", "button"):
            self.part = None
        if tag == "div":
            self.slot = None


def read_html(html):
    parser = VoyageRow()
    parser.feed(html)
    parser.close()
    return parser.spec


def tag(name, attrs, children):
    attributes = "".join(f' {key}="{escape(str(value))}"' for key, value in attrs.items())
    return f"<{name}{attributes}>{children}</{name}>"


def write_html(spec):
    label_id = "voyage-row.label"
    children = tag("span", {"data-part": label_id}, escape(spec["parts"][label_id]["text"]))
    actions = {part["instance_id"]: (part_id, part)
               for part_id, part in spec["parts"].items() if part["role"] == "button"}
    for name, slot in spec["slots"].items():
        buttons = []
        for instance_id in slot["children"]:
            part_id, part = actions[instance_id]
            buttons.append(tag("button", {
                "data-part": part_id, "data-kind": part["kind"], "data-instance": instance_id,
                "data-operation": part["operation"], "data-key": part["keys"][0],
                "aria-label": part["label"],
            }, escape(part["text"])))
        children += tag("div", {"data-slot": name, "data-accepts": slot["accepts"][0]},
                        "".join(buttons))
    return tag("article", {
        "data-kind": spec["kind"], "data-instance": spec["instance_id"],
        "data-version": spec["spec_version"], "data-background": spec["tokens"]["background"],
        "aria-label": spec["label"],
    }, children)


if __name__ == "__main__":
    edited = read_html(Path(__file__).with_name("edited.html").read_text())
    if sys.argv[1:] == ["verify"]:
        exported = json.load(sys.stdin)
        returned = read_html(write_html(exported))
        if returned != exported or returned != edited:
            sys.exit("The gpui export changed the Voyage row.")
    else:
        before = read_html(Path(__file__).with_name("before.html").read_text())
        assert before["label"] != edited["label"]
        assert before["tokens"] != edited["tokens"]
        assert before["parts"]["voyage-row.action"]["operation"] != edited["parts"]["voyage-row.action"]["operation"]
        assert before["slots"] != edited["slots"]
        json.dump(edited, sys.stdout)
