"""Build the small RGBA sprite sheets used by the desktop renderer.

Run with Pillow and NumPy from the repository root:
python blender/prepare_reward_motion.py _handoff/out/squirrel-gif-received
"""

import argparse
from pathlib import Path

import numpy as np
from PIL import Image, ImageSequence


SIDE = 128
FRAMES = 16
ROOT = Path(__file__).resolve().parents[1]
SOURCES = {
    "acorn": "ornaments/squirrel-acorn.png",
    "lantern": "ornaments/squirrel-forest-lantern.png",
    "snow-globe": "ornaments/squirrel-snow-globe.png",
    "firefly": "squirrel/firefly.png",
    "topper-star": "toppers/star.png",
}


def foreground_bounds(sprite):
    return sprite.getchannel("A").point(lambda a: 255 if a >= 96 else 0).getbbox()


def align(frames, original):
    left, top, right, bottom = foreground_bounds(frames[0])
    x, y, x1, y1 = foreground_bounds(original)
    sx, sy = (right - left) / (x1 - x), (bottom - top) / (y1 - y)
    transform = (sx, 0, left - sx * x, 0, sy, top - sy * y)
    return [
        frame.transform(original.size, Image.Transform.AFFINE, transform, Image.Resampling.BICUBIC)
        for frame in frames
    ]


def coordinates(original):
    left, top, right, bottom = foreground_bounds(original)
    y, x = np.indices((SIDE, SIDE), dtype=np.float32)
    return (x - left) / (right - left), (y - top) / (bottom - top)


def soft_ellipse(x, y, cx, cy, rx, ry):
    distance = np.hypot((x - cx) / rx, (y - cy) / ry)
    return np.clip((1 - distance) * 3, 0, 1)


def cycle_smooth(values):
    return (np.roll(values, 1, axis=0) + values * 2 + np.roll(values, -1, axis=0)) / 4


def close_loop(values):
    edge = (values[-1] + values[0]) / 2
    for offset, strength in enumerate((.85, .45, .15)):
        values[offset] = values[offset] * (1 - strength) + edge * strength
        values[-1 - offset] = values[-1 - offset] * (1 - strength) + edge * strength
    return values


def sampled(frames):
    if len(frames) < 2:
        raise ValueError("The reference must contain at least two animation frames.")
    return [frames[i * len(frames) // FRAMES] for i in range(FRAMES)]


def acorn_motion(original, frames):
    x, y, x1, y1 = foreground_bounds(original)
    angles = []
    for frame in frames:
        left, top, right, bottom = foreground_bounds(frame)
        angles.append((left + right) / 2)
    swing = np.array(angles) - np.mean(angles)
    swing *= 4 / max(1, np.abs(swing).max())
    pivot = ((x + x1) / 2, y + (y1 - y) * 0.05)
    return [
        original.rotate(float(angle), resample=Image.Resampling.BICUBIC, center=pivot)
        for angle in cycle_smooth(swing)
    ]


def firefly_motion(original, frames):
    widths = [right - left for left, _, right, _ in map(foreground_bounds, frames)]
    wingspan = np.array(widths) - np.mean(widths)
    wingspan *= 0.15 / max(1, np.abs(wingspan).max())
    x, y = coordinates(original)
    body = np.asarray(original).astype(np.float32)
    wing = np.clip((np.abs(x - .5) - .16) / .16, 0, 1)[:, :, None]
    abdomen = soft_ellipse(x, y, .5, .76, .13, .22)[:, :, None]
    result = []
    for i, span in enumerate(cycle_smooth(wingspan)):
        middle = SIDE / 2
        scale = 1 / (1 + float(span))
        transformed = original.transform(
            original.size, Image.Transform.AFFINE,
            (scale, 0, middle * (1 - scale), 0, 1, 0),
            Image.Resampling.BICUBIC,
        )
        rgba = body + (np.asarray(transformed) - body) * wing
        glow = (1 + np.cos(i * 2 * np.pi / FRAMES)) / 2
        rgba[:, :, :3] += abdomen * np.array([18, 30, 8]) * glow
        result.append(Image.fromarray(np.uint8(np.clip(rgba, 0, 255))))
    return result


def light_motion(name, original, frames):
    original_pixels = np.asarray(original).astype(np.float32)
    aligned = np.stack([np.asarray(f).astype(np.float32) for f in align(frames, original)])
    value = aligned[:, :, :, :3] @ np.array([.25, .6, .15], dtype=np.float32)
    # Measure changes over time inside the subject. Keep the final alpha and
    # all static material from the original sprite.
    delta = value - np.median(value, axis=0)
    if name in ("snow-globe", "topper-star"):
        delta = close_loop(delta)
    delta = cycle_smooth(delta)
    stable = np.min(aligned[:, :, :, 3], axis=0) / 255
    x, y = coordinates(original)
    if name == "lantern":
        mask = soft_ellipse(x, y, .48, .65, .43, .22)
        amount = np.clip(delta * 1.4, -26, 48)
        tint = np.array([1.0, .83, .55])
    elif name == "snow-globe":
        mask = soft_ellipse(x, y, .50, .58, .44, .27)
        # A local mean suppresses slow all-over reflections while retaining flakes.
        blur = sum(np.roll(delta, offset, axis=axis)
                   for axis in (1, 2) for offset in (-3, -1, 1, 3)) / 8
        amount = np.clip((delta - blur) * 2.2, 0, 58)
        tint = np.array([1.0, 1.0, .95])
    else:
        mask = np.ones((SIDE, SIDE))
        amount = np.clip(delta * 1.6, 0, 73)
        tint = np.array([1.0, .9, .71])
    mask *= stable * (original_pixels[:, :, 3] / 255)
    result = []
    for light in amount:
        rgba = original_pixels.copy()
        rgba[:, :, :3] += (light * mask)[:, :, None] * tint
        result.append(Image.fromarray(np.uint8(np.clip(rgba, 0, 255))))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    args = parser.parse_args()
    output = ROOT / "assets/reward-motion"
    output.mkdir(exist_ok=True)
    for name, source in SOURCES.items():
        with Image.open(ROOT / "assets" / source) as image:
            original = image.convert("RGBA").resize((SIDE, SIDE), Image.Resampling.LANCZOS)
        with Image.open(args.input / f"{name}.gif") as image:
            frames = sampled([f.convert("RGBA") for f in ImageSequence.Iterator(image)])
        if name == "acorn":
            motion = acorn_motion(original, frames)
        elif name == "firefly":
            motion = firefly_motion(original, frames)
        else:
            motion = light_motion(name, original, frames)
        sheet = Image.new("RGBA", (SIDE * 4, SIDE * 4))
        for i, frame in enumerate(motion):
            sheet.paste(frame, (i % 4 * SIDE, i // 4 * SIDE))
        path = output / f"{name}.png"
        sheet.save(path, optimize=True)
        print(f"{path.name}: {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
