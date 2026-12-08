"""Compare equal-sized working areas of the approved Home and the native walk."""

import argparse
import json
from pathlib import Path

from PIL import Image, ImageChops


def delta_stats(reference, native):
    channels = ImageChops.difference(reference, native).split()
    max_delta = ImageChops.lighter(ImageChops.lighter(channels[0], channels[1]), channels[2])
    histogram = max_delta.histogram()
    pixels = sum(histogram)
    return max_delta, {
        "pixels": pixels,
        "different_pixels": pixels - histogram[0],
        "channel_delta_over_16": sum(histogram[17:]),
        "mean_max_channel_delta": round(sum(step * count for step, count in enumerate(histogram)) / pixels, 3),
    }


def region(value):
    name, _, coordinates = value.partition("=")
    try:
        x, y, width, height = map(int, coordinates.split(","))
    except ValueError as error:
        raise argparse.ArgumentTypeError("Use NAME=X,Y,WIDTH,HEIGHT.") from error
    if not name or min(x, y) < 0 or min(width, height) < 1:
        raise argparse.ArgumentTypeError("Use a name and a positive size within the viewport.")
    return name, (x, y, x + width, y + height)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("native", type=Path)
    parser.add_argument("--native-top", type=int, default=0, help="height of the native walk chrome in pixels")
    parser.add_argument("--region", type=region, action="append", default=[])
    parser.add_argument("--output", type=Path, help="directory for the cropped native frame and difference image")
    args = parser.parse_args()

    reference = Image.open(args.reference).convert("RGB")
    native = Image.open(args.native).convert("RGB")
    width, height = reference.size
    area = (0, args.native_top, width, args.native_top + height)
    if args.native_top < 0 or native.width != width or native.height < area[3]:
        parser.error("The native frame must contain the full reference viewport at the same scale.")
    native = native.crop(area)
    difference, whole = delta_stats(reference, native)
    report = {"size": reference.size, "home": whole, "regions": {}}
    for name, bounds in args.region:
        if bounds[2] > width or bounds[3] > height:
            parser.error(f"Region {name} exceeds the viewport.")
        _, report["regions"][name] = delta_stats(reference.crop(bounds), native.crop(bounds))
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
        native.save(args.output / "home-native.png")
        difference.save(args.output / "home-difference.png")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
