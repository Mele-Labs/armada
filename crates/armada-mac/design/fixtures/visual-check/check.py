"""Local Stitch/GPUI visual comparison for the onboarding pilot."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "home"))
from compare import delta_stats

HERE = Path(__file__).resolve().parent
STITCH_EXPORT = "stitch_armada_ai_workspace_ui/onboarding_first_run_interactive_prototype/code.html"
STITCH_SHA256 = "ee07522aa32ec3562c0eca8a65bb8040f7803a7bdccf0c81a4eea695e011780c"
TIMES = (0, 600, 800)
FRAMES = ("setup", *(f"{mode}-{time}" for mode in ("motion", "reduced") for time in TIMES))
PROOFS = {
    "footer": ("repo.shop-web.footer", "missing part"),
    "weight": ("repo.shop-web.title", "font weight"),
    "corners": ("repo.shop-web", "painted corners"),
    "motion": ("scan.avatar", "motion"),
}


def capture_native(binary, output, frames, fault=None):
    output.mkdir()
    for frame in frames:
        env = dict(os.environ)
        env.pop("ARMADA_VISUAL_FAULT", None)
        env.pop("ARMADA_DISCOVERY_MOTION_MS", None)
        env.pop("ARMADA_BOOT_FRAME", None)
        env.update(ARMADA_ONBOARDING_STAGE="setup" if frame == "setup" else "discovery",
                   ARMADA_ONBOARDING_PNG=str(output / f"{frame}.png"),
                   ARMADA_VISUAL_PARTS=str(output / f"{frame}.json"))
        if frame.startswith("motion-"):
            env["ARMADA_DISCOVERY_MOTION_MS"] = frame.split("-")[1]
        if fault:
            env["ARMADA_VISUAL_FAULT"] = fault
        subprocess.run([binary], env=env, check=True)


def load_frame(folder, frame):
    manifest = json.loads((folder / f"{frame}.json").read_text())
    viewport = tuple(map(round, manifest["viewport"]))
    if manifest["version"] != 1 or viewport != (1440, 1024) or not manifest["parts"]:
        raise ValueError(f"invalid part capture {folder.name}/{frame}")
    image = Image.open(folder / f"{frame}.png").convert("RGB")
    if image.size not in (viewport, tuple(size * 2 for size in viewport)):
        raise ValueError(f"unexpected capture dimensions {image.size} for {folder.name}/{frame}")
    return manifest["parts"], image.resize(viewport, Image.Resampling.LANCZOS)


def crop(image, part):
    x, y, width, height = part["bounds"]
    bounds = round(x), round(y), round(x + width), round(y + height)
    if min(width, height) < 1 or bounds[0] < 0 or bounds[1] < 0 or bounds[2] > image.width or bounds[3] > image.height:
        raise ValueError(f"part outside capture: {part['bounds']}")
    return image.crop(bounds)


def delta(first, second):
    return max(abs(a - b) for a, b in zip(first, second))


def surface_color(image):
    # The pilot cards have clear fill at this inset, above their content.
    return image.getpixel((image.width // 2, 6))


def corner_signal(image):
    fill = surface_color(image)
    y = image.height - 3
    return [delta(fill, image.getpixel((x, y))) for x in (2, image.width - 3)]


def part_order(parts, parent):
    children = [(key, part["bounds"]) for key, part in parts.items() if part["parent"] == parent]
    return [key for key, _ in sorted(children, key=lambda item: (round(item[1][1] / 4), item[1][0]))]


def compare_frame(left, right, frame, output, same_renderer=False):
    expected, reference = load_frame(left, frame)
    actual, native = load_frame(right, frame)
    findings, pixels = [], {}

    def flag(part, check, expected, actual):
        findings.append(dict(frame=frame, part=part, check=check, expected=expected, actual=actual))

    for key in sorted(expected.keys() - actual.keys()):
        flag(key, "missing part", "present", "missing")
        crop(reference, expected[key]).save(output / f"{frame}-{key}-reference.png")
    for key in sorted(actual.keys() - expected.keys()):
        flag(key, "unexpected part", "absent", "present")
    for key in sorted(expected.keys() & actual.keys()):
        a, b = expected[key], actual[key]
        if a["parent"] != b["parent"]:
            flag(key, "parent", a["parent"], b["parent"])
        if key.endswith(".title") and a["font_weight"] != b["font_weight"]:
            flag(key, "font weight", a["font_weight"], b["font_weight"])
        if key.endswith(".title"):
            families = {"Voyage Label": "Mona Sans", "Maritime Body": "Commissioner"}
            if a["font_family"] != families.get(b["font_family"], b["font_family"]):
                flag(key, "font family", a["font_family"], b["font_family"])
            if abs(a["font_size"] - b["font_size"]) > 0.5:
                flag(key, "font size", a["font_size"], b["font_size"])
        card = key == "scan" or (key.startswith("repo.") and key.count(".") == 1)
        if card or key.endswith(".footer"):
            for field, check in (("radii", "corner radius"), ("borders", "border width")):
                if delta(a[field], b[field]) > 0.5:
                    flag(key, check, a[field], b[field])
            if a["border_color"] and b["border_color"] and delta(a["border_color"], b["border_color"]) > 0.06:
                flag(key, "border color", a["border_color"], b["border_color"])
        ref_crop, app_crop = crop(reference, a), crop(native, b)
        if card:
            fill_a, fill_b = surface_color(ref_crop), surface_color(app_crop)
            if delta(fill_a, fill_b) > 10:
                flag(key, "painted fill", fill_a, fill_b)
            ca, cb = corner_signal(ref_crop), corner_signal(app_crop)
            if any(old >= 6 and new <= 3 for old, new in zip(ca, cb)):
                flag(key, "painted corners", ca, cb)
        # Crop each renderer by its own bounds. Changes in geometry are reported separately.
        normalized = app_crop.resize(ref_crop.size, Image.Resampling.LANCZOS)
        diff, stats = delta_stats(ref_crop, normalized)
        stats["reference_bounds"] = a["bounds"]
        stats["native_bounds"] = b["bounds"]
        pixels[key] = stats
        if card and stats["channel_delta_over_16"] / stats["pixels"] > 0.20:
            flag(key, "pixel difference", "≤ 20% of crop above 16 RGB levels",
                 round(100 * stats["channel_delta_over_16"] / stats["pixels"], 1))
        if card and delta(a["bounds"][2:], b["bounds"][2:]) > (1 if same_renderer else 12):
            flag(key, "card size", a["bounds"][2:], b["bounds"][2:])
        if any(finding["part"] == key for finding in findings):
            ref_crop.save(output / f"{frame}-{key}-reference.png")
            app_crop.save(output / f"{frame}-{key}-native.png")
            diff.save(output / f"{frame}-{key}-diff.png")
    # Check ordering within the handoff's named containers. Animated children move independently.
    if frame == "setup":
        for parent in (None, *[key for key, part in expected.items() if part["parent"] is None]):
            a, b = part_order(expected, parent), part_order(actual, parent)
            if set(a) == set(b) and a != b:
                flag(parent or "repositories", "part order", a, b)
    return findings, pixels


def compare_motion(left, right, mode):
    findings = []
    for part in ("scan.avatar", "scan.spyglass", "scan.radar"):
        def trajectory(folder):
            centers, widths, opacities = [], [], []
            for time in TIMES:
                parts, _ = load_frame(folder, f"{mode}-{time}")
                if part not in parts:
                    return None
                x, y, width, height = parts[part]["bounds"]
                centers.append((x + width / 2, y + height / 2))
                widths.append(width)
                opacities.append(parts[part]["opacity"])
            origin = centers[0]
            return {
                "motion": [[round(point[0] - origin[0], 2), round(point[1] - origin[1], 2)] for point in centers],
                "scale": [round(width / widths[0], 2) for width in widths],
                "opacity": [round(opacity, 2) for opacity in opacities],
            }
        a, b = trajectory(left), trajectory(right)
        if a is None or b is None:
            continue
        if any(delta(expected, actual) > (0.5 if mode == "reduced" else 1.5)
               for expected, actual in zip(a["motion"], b["motion"])):
            findings.append(dict(frame=mode, part=part, check="motion", expected=a["motion"], actual=b["motion"]))
        if part == "scan.radar":
            for check, tolerance in (("scale", 0.15), ("opacity", 0.30)):
                # Reduced Motion compares variation from the first frame. The renderers
                # may intentionally use different static opacity or size.
                expected, actual = a[check], b[check]
                if mode == "reduced":
                    expected = [round(value - expected[0], 2) for value in expected]
                    actual = [round(value - actual[0], 2) for value in actual]
                    tolerance = 0.03
                if delta(expected, actual) > tolerance:
                    findings.append(dict(frame=mode, part=part, check=check, expected=expected, actual=actual))
    return findings


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stitch_zip", type=Path, help="approved Stitch 4 export archive")
    parser.add_argument("native_binary", type=Path, help="built armada-mac executable")
    parser.add_argument("output", type=Path, help="new directory for report, frames and crops")
    parser.add_argument("--prove", action="store_true", help="also capture and diagnose four injected defects")
    args = parser.parse_args()
    if hashlib.sha256(args.stitch_zip.read_bytes()).hexdigest() != STITCH_SHA256:
        parser.error("the archive does not match the pinned onboarding design")
    output = args.output.resolve()
    output.mkdir(parents=True)
    with ZipFile(args.stitch_zip) as archive:
        source = output / "onboarding.html"
        source.write_bytes(archive.read(STITCH_EXPORT))
    reference, native, crops = (output / name for name in ("reference", "native", "crops"))
    reference.mkdir()
    crops.mkdir()
    subprocess.run(["node", HERE / "capture.cjs", source, HERE.parent / "onboarding/quartermaster.png", reference], check=True)
    binary = args.native_binary.resolve()
    capture_native(binary, native, FRAMES)
    report = {"findings": [], "pixels": {}, "proofs": {}}
    for frame in FRAMES:
        findings, stats = compare_frame(reference, native, frame, crops)
        report["findings"].extend(findings)
        report["pixels"][frame] = stats
    for mode in ("motion", "reduced"):
        report["findings"].extend(compare_motion(reference, native, mode))

    if args.prove:
        for fault, expected in PROOFS.items():
            injected = output / fault
            frames = tuple(f"motion-{time}" for time in TIMES) if fault == "motion" else ("setup",)
            capture_native(binary, injected, frames, fault)
            if fault == "motion":
                findings = compare_motion(native, injected, "motion")
            else:
                findings, _ = compare_frame(native, injected, "setup", injected, same_renderer=True)
            caught = any((finding["part"], finding["check"]) == expected for finding in findings)
            report["proofs"][fault] = {"caught": caught, "expected": expected, "findings": findings}
            print(f"{'Caught' if caught else 'Missed'} {fault}: {expected[0]} / {expected[1]}")

    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    for finding in report["findings"][:12]:
        print(f"{finding['frame']} · {finding['part']} · {finding['check']}")
    print(f"{len(report['findings'])} Stitch/GPUI findings. Report at {output / 'report.json'}")
    if args.prove:
        return int(any(not proof["caught"] for proof in report["proofs"].values()))
    return int(bool(report["findings"]))


if __name__ == "__main__":
    sys.exit(main())
