"""Check a version-1 component handoff without executing HTML or using a model."""

import argparse
from collections import Counter
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import sys

FIXTURES = Path(__file__).resolve().parents[1]
REPO = FIXTURES.parents[3]
ID = re.compile(r"[a-z][a-z0-9_.-]*")
INTERACTIVE = {"button", "checkbox", "combobox", "link", "menuitem", "radio", "slider", "switch", "tab", "textbox"}


class Parts(HTMLParser):
    def __init__(self):
        super().__init__()
        self.parts = []

    def handle_starttag(self, tag, attributes):
        attrs = dict(attributes)
        if "data-part" in attrs:
            self.parts.append((tag, attrs))


def read_json(path):
    def object_entries(entries):
        result = {}
        for key, value in entries:
            if key in result:
                raise ValueError(f"duplicate JSON key {key!r}")
            result[key] = value
        return result
    return json.loads(path.read_text(), object_pairs_hook=object_entries)


def validate(spec, operation_ids, token_ids, html=None):
    errors = []
    if not isinstance(spec, dict) or type(spec.get("spec_version")) is not int or spec["spec_version"] != 1:
        return ["expected component interchange spec_version 1"]
    for key in ("kind", "instance_id"):
        value = spec.get(key)
        if not isinstance(value, str) or not ID.fullmatch(value):
            errors.append(f"{key}: stable identifier required")
    parts, slots, focus, bindings = (spec.get(key) for key in ("parts", "slots", "focus", "tokens"))
    if not isinstance(parts, dict) or not parts or not isinstance(slots, dict) or not isinstance(bindings, dict):
        return errors + ["expected nonempty parts and object-valued slots and tokens"]
    if not isinstance(focus, list) or any(not isinstance(part, str) for part in focus):
        return errors + ["focus must be a list of part IDs"]
    if len(focus) != len(set(focus)):
        errors.append("focus: repeated part ID")
    for property_name, token in bindings.items():
        if not isinstance(token, str) or token not in token_ids:
            errors.append(f"tokens.{property_name}: unregistered token {token!r}")
    instances = {}
    for part_id, part in parts.items():
        if not ID.fullmatch(part_id) or not isinstance(part, dict):
            errors.append(f"{part_id}: invalid part")
            continue
        role = part.get("role")
        if not isinstance(role, str) or not role.strip():
            errors.append(f"{part_id}: accessible role missing")
        operation = part.get("operation")
        if isinstance(role, str) and (role in INTERACTIVE or operation is not None):
            label, keys = part.get("label"), part.get("keys")
            if not isinstance(label, str) or not label.strip():
                errors.append(f"{part_id}: accessible name missing")
            if not isinstance(operation, str) or operation not in operation_ids:
                errors.append(f"{part_id}: unregistered operation {operation!r}")
            if not isinstance(keys, list) or not keys or any(not isinstance(key, str) or not key.strip() for key in keys):
                errors.append(f"{part_id}: keyboard binding missing")
            if part_id not in focus:
                errors.append(f"{part_id}: actionable part missing from focus order")
        if "instance_id" in part:
            instance = part["instance_id"]
            if not isinstance(instance, str) or not ID.fullmatch(instance) or instance in instances or instance == spec.get("instance_id"):
                errors.append(f"{part_id}: invalid or repeated child instance ID")
            else:
                instances[instance] = part.get("kind")
    for part in focus:
        if part not in parts:
            errors.append(f"focus: unknown part {part}")
    owners = set()
    for name, slot in slots.items():
        accepts = slot.get("accepts") if isinstance(slot, dict) else None
        children = slot.get("children") if isinstance(slot, dict) else None
        if not isinstance(accepts, list) or not isinstance(children, list):
            errors.append(f"slots.{name}: expected accepts and children lists")
            continue
        for child in children:
            if not isinstance(child, str) or child not in instances:
                errors.append(f"slots.{name}: unknown child {child!r}")
            elif child in owners:
                errors.append(f"slots.{name}: child {child} has more than one owner")
            else:
                owners.add(child)
                if instances[child] not in accepts:
                    errors.append(f"slots.{name}: incompatible child {child}")
    for child in instances.keys() - owners:
        errors.append(f"{child}: child has no parent slot")
    if html is not None:
        parser = Parts()
        parser.feed(html)
        parser.close()
        counts = Counter(attrs["data-part"] for _, attrs in parser.parts)
        for part_id in parts.keys() - counts.keys():
            errors.append(f"{part_id}: missing from annotated HTML")
        for part_id, count in counts.items():
            if count != 1 or part_id not in parts:
                errors.append(f"{part_id}: unexpected or repeated HTML part")
        for tag, attrs in parser.parts:
            part = parts.get(attrs["data-part"])
            if not isinstance(part, dict) or part.get("operation") is None:
                continue
            if tag != "button" and attrs.get("role") != part.get("role"):
                errors.append(f"{attrs['data-part']}: HTML role differs")
            if attrs.get("aria-label") != part.get("label"):
                errors.append(f"{attrs['data-part']}: HTML accessible name differs")
            if attrs.get("data-operation") != part["operation"]:
                errors.append(f"{attrs['data-part']}: HTML operation differs")
    return sorted(errors)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("spec", type=Path)
    parser.add_argument("--html", type=Path, help="static annotated export for this component")
    parser.add_argument("--operation", action="append", default=[], help="allow a named operation registered by the host")
    args = parser.parse_args()
    try:
        classic = read_json(REPO / "packages/tokens/tokens.json")
        chartroom = (FIXTURES / "home/maritime-home.css").read_text()
        names = {token["name"].removeprefix("--") for token in classic["tokens"]}
        names.update(re.findall(r"(?m)^\s*--([a-z0-9-]+):", chartroom))
        issues = validate(read_json(args.spec), set(args.operation), names, args.html.read_text() if args.html else None)
    except (OSError, ValueError) as error:
        parser.exit(2, f"{error}\n")
    print(json.dumps({"spec": args.spec.name, "issues": issues}, indent=2))
    return int(bool(issues))


if __name__ == "__main__":
    sys.exit(main())
