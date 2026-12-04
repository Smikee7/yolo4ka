"""Pack the registered transparent preview PNGs into the app's embedded sprite sheet."""

import argparse
import json
from pathlib import Path

from PIL import Image


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("preview", type=Path, help="directory containing frames/ and registration.json")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    registration = json.loads((args.preview / "registration.json").read_text())
    frames = registration["frames"]
    if (
        registration["fps"] != 24
        or registration["tree_size"] != [597, 720]
        or registration["crop_on_tree_left_top_right_bottom"] != [28, 286, 404, 492]
        or registration["pixels_per_tree_texel"] != 2
        or len(frames) != 36
    ):
        raise ValueError("Unexpected spruce animation registration")
    width, height, columns = 376, 206, 6
    sheet = Image.new("RGBA", (columns * width, columns * height))
    for index, frame in enumerate(frames):
        with Image.open(args.preview / "frames" / frame["png"]) as image:
            if image.mode != "RGBA" or image.size != (width * 2, height * 2):
                raise ValueError(f"Unexpected sprite dimensions or format for {frame['png']}")
            sprite = image.resize((width, height), Image.Resampling.LANCZOS)
            sheet.paste(sprite, (index % columns * width, index // columns * height))
    sheet.save(args.output, optimize=True)


if __name__ == "__main__":
    main()
