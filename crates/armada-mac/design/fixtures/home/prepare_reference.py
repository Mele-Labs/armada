"""Prepare the pinned Home source for a static, local browser capture."""

import argparse
import hashlib
import re
from pathlib import Path

HOME_SHA256 = "7463e6b4c9fb8b4d995933b81f8185a79517e9a66a400a2b0f9f121787435907"


def prepare(archive, tokens):
    source = (archive / "new-app-prototype.html").read_bytes()
    digest = hashlib.sha256(source).hexdigest()
    if digest != HOME_SHA256:
        raise ValueError(f"Home revision mismatch. Expected {HOME_SHA256}, got {digest}.")
    html = source.decode()
    html = re.sub(r"<script\b[^>]*>[\s\S]*?</script\s*>", "", html, flags=re.I)
    html = re.sub(
        r"<button\b[^>]*>\s*<span\b[^>]*>grid_view</span>\s*<span\b[^>]*>Reshape</span>\s*</button>",
        "", html,
    )
    html = re.sub(r'(src|href)="(/[^"]+)"', lambda match: (
        f'{match[1]}="{(archive / match[2].lstrip("/")).as_uri()}"'
    ), html)
    html = re.sub(r'url\("(/[^"]+)"\)', lambda match: (
        f'url("{(archive / match[1].lstrip("/")).as_uri()}")'
    ), html)
    html = html.replace('href="packages/tokens/tokens.css"', f'href="{tokens.as_uri()}"')
    for post in ("first-mate", "navigator", "bosun"):
        html = html.replace(f"/crew-avatars/animated/{post}.webp", f"/crew-avatars/static/{post}.png")
    return html


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("tokens", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(prepare(args.archive.resolve(), args.tokens.resolve()))
