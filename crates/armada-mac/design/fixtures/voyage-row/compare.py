"""Measure the two Voyage rows in a full-size parity walk PNG. Requires Pillow."""

import argparse
import json
import re
from pathlib import Path

from PIL import Image, ImageChops, ImageOps


def token_color(sheet, token):
    value = re.search(rf"--{token}: #([0-9a-fA-F]{{6}});", sheet)
    if not value:
        raise ValueError(f"Missing color token {token}")
    return bytes.fromhex(value[1])


def color_bounds(image, color, tolerance=0):
    channels = image.split()
    masks = [channel.point([255 if abs(byte - value) <= tolerance else 0 for byte in range(256)])
             for channel, value in zip(channels, color)]
    return ImageChops.multiply(ImageChops.multiply(masks[0], masks[1]), masks[2]).getbbox()


def crop_row(panel, background, action):
    bounds = color_bounds(panel, background)
    if bounds is None:
        raise ValueError("Could not locate the row background in one panel.")
    left, top, right, bottom = bounds
    middle_x = (left + right) // 2
    middle_y = (top + bottom) // 2

    def near_background(x, y):
        return all(abs(actual - expected) <= 8
                   for actual, expected in zip(panel.getpixel((x, y)), background))

    while top > 0 and near_background(middle_x, top - 1):
        top -= 1
    while bottom < panel.height and near_background(middle_x, bottom):
        bottom += 1
    while left > 0 and near_background(left - 1, middle_y):
        left -= 1
    while right < panel.width and near_background(right, middle_y):
        right += 1
    row = panel.crop((left, top, right, bottom))
    button = color_bounds(row, action)
    if button is None:
        raise ValueError("Could not locate the amber action in one row.")
    return row, button


def pixel_stats(left, right):
    delta = ImageChops.difference(left, right)
    channels = delta.split()
    maximum = ImageChops.lighter(ImageChops.lighter(channels[0], channels[1]), channels[2])
    histogram = maximum.histogram()
    pixels = sum(histogram)
    return maximum, {
        "pixels": pixels,
        "different_pixels": pixels - histogram[0],
        "pixels_with_channel_delta_over_16": sum(histogram[17:]),
        "mean_max_channel_delta": round(sum(value * count for value, count in enumerate(histogram)) / pixels, 3),
    }


def compare(path, output):
    sheet = Path(__file__).with_name("row.css").read_text()
    background = token_color(sheet, "bg-hover")
    action = token_color(sheet, "primary")
    image = Image.open(path).convert("RGB")
    width, height = image.size
    midpoint = width // 2
    html, html_button = crop_row(image.crop((0, 0, midpoint, height)), background, action)
    gpui, gpui_button = crop_row(image.crop((midpoint, 0, width, height)), background, action)
    canvas_size = tuple(map(max, zip(html.size, gpui.size)))
    left = Image.new("RGB", canvas_size)
    right = Image.new("RGB", canvas_size)
    left.paste(html, (0, 0))
    right.paste(gpui, (0, 0))
    per_pixel_max, row_stats = pixel_stats(left, right)
    html_action = html.crop(html_button)
    gpui_action = gpui.crop(gpui_button)
    shared_action_size = tuple(map(min, zip(html_action.size, gpui_action.size)))
    shared_action_bounds = (0, 0, *shared_action_size)
    _, action_stats = pixel_stats(
        html_action.crop(shared_action_bounds), gpui_action.crop(shared_action_bounds),
    )
    if output:
        output.mkdir(parents=True, exist_ok=True)
        left.save(output / f"{path.stem}-html.png")
        right.save(output / f"{path.stem}-gpui.png")
        # Brighten the largest per-channel difference so small edges are visible.
        ImageOps.autocontrast(per_pixel_max).save(output / f"{path.stem}-difference.png")
    return {
        "frame": path.name,
        "row_size": {"html": html.size, "gpui": gpui.size},
        "amber_action_bounds": {"html": html_button, "gpui": gpui_button},
        "aligned_row": row_stats,
        "aligned_amber_action": action_stats,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frames", nargs="+", type=Path, help="full-size parity walk PNGs")
    parser.add_argument("--output", type=Path, help="directory for aligned crops and difference maps")
    args = parser.parse_args()
    print(json.dumps([compare(frame, args.output) for frame in args.frames], indent=2))
