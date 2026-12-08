"""Capture a suite of Armada Mac states and compare pinned reference images."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "home"))
from compare import delta_stats

VIEWPORT = (1440, 1024)
REGIONS = {"rail": (0, 0, 232, 1024), "content": (232, 0, 1440, 1024)}


def load_image(path):
    with Image.open(path) as image:
        if image.size not in (VIEWPORT, (2880, 2048)):
            raise ValueError(f"{path}: expected a 1440 × 1024 or 2× Retina capture, got {image.size}")
        return image.convert("RGB").resize(VIEWPORT, Image.Resampling.LANCZOS)


def run_case(case, binary, output, base):
    state = case["state"]
    if not re.fullmatch(r"[a-z0-9-]+", state):
        raise ValueError(f"invalid state name {state!r}")
    folder = output / state
    folder.mkdir()
    native_path = folder / "native.png"
    env = {name: value for name, value in os.environ.items()
           if name not in {"ARMADA_VISUAL_FAULT", "ARMADA_VISUAL_PARTS",
                           "ARMADA_DISCOVERY_MOTION_MS", "ARMADA_BOOT_FRAME"}}
    if case.get("boot_frame") is not None:
        env["ARMADA_BOOT_FRAME"] = str(case["boot_frame"])
    if case.get("motion_ms") is not None:
        env["ARMADA_DISCOVERY_MOTION_MS"] = str(case["motion_ms"])
    env.update(ARMADA_ONBOARDING_STAGE=case.get("stage", state), ARMADA_ONBOARDING_PNG=str(native_path))
    process = subprocess.run([binary], env=env, capture_output=True, text=True, timeout=30)
    if process.returncode:
        raise ValueError(f"capture failed for {state}: {process.stderr.strip()}")
    native = load_image(native_path)
    if "reference" not in case:
        return {"state": state, "status": "captured", "note": case["note"]}
    reference_path = base / case["reference"]
    digest = hashlib.sha256(reference_path.read_bytes()).hexdigest()
    if digest != case["sha256"]:
        raise ValueError(f"{state}: reference image digest changed")
    reference = load_image(reference_path)
    report = {"state": state, "status": "compared", "source": case["source"], "sha256": digest, "regions": {}}
    reference.save(folder / "reference.png")
    native.save(folder / "native-1x.png")
    diff, report["whole"] = delta_stats(reference, native)
    diff.save(folder / "difference.png")
    for name, bounds in REGIONS.items():
        _, report["regions"][name] = delta_stats(reference.crop(bounds), native.crop(bounds))
    preview = Image.new("RGB", (1440, 512))
    preview.paste(reference.resize((720, 512), Image.Resampling.LANCZOS), (0, 0))
    preview.paste(native.resize((720, 512), Image.Resampling.LANCZOS), (720, 0))
    preview.save(folder / "comparison.png")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", type=Path, help="JSON list of cases with a state and pinned reference or a coverage note")
    parser.add_argument("native_binary", type=Path)
    parser.add_argument("output", type=Path, help="new directory for images and report")
    args = parser.parse_args()
    cases = json.loads(args.suite.read_text())
    if not cases or len({case["state"] for case in cases}) != len(cases):
        parser.error("provide nonempty cases with unique state names")
    output = args.output.resolve()
    output.mkdir(parents=True)
    def checked(case):
        try:
            return run_case(case, args.native_binary.resolve(), output, args.suite.resolve().parent)
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            return {"state": case["state"], "status": "error", "note": str(error)}
    with ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(checked, cases))
    (output / "report.json").write_text(json.dumps(results, indent=2) + "\n")
    for result in results:
        print(f"{result['status']:8} {result['state']} {result.get('note', '')}".rstrip())
    return int(any(result["status"] == "error" for result in results))


if __name__ == "__main__":
    sys.exit(main())
