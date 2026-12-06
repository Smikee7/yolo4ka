"""Pack high-resolution visits from the source videos and the approved frame ranges."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import io
import json
from pathlib import Path
import runpy
import struct

import cv2
import numpy as np
from PIL import Image

CLIPS = {
    "lower": "r0_06_feed_and_leave",
    "middle": "r1_00_cross_visit",
    "upper": "r2_06_headfirst_descent",
}
SIZE = (492, 600)
SCALE = 3
PACK_NAME = "elochka-squirrel-v1.pack"
PACK_MAGIC = b"ELOVIS1\0"


def patch_bytes(tree, mask, crop_box):
    tree = tree.resize(SIZE, Image.Resampling.LANCZOS, box=crop_box)
    mask = Image.fromarray(mask).resize(SIZE, Image.Resampling.LANCZOS, box=crop_box)
    actor = np.asarray(mask)
    silhouette = (actor >= 8).astype(np.uint8)
    if not silhouette.any():
        return b""
    distance = cv2.distanceTransform(1 - silhouette, cv2.DIST_L2, cv2.DIST_MASK_PRECISE)
    feather = np.clip((10 * SCALE - distance) / (7 * SCALE), 0.0, 1.0)
    feather = (255 * feather * feather * (3 - 2 * feather)).round().astype(np.uint8)
    feather = np.maximum(feather, actor)
    box = Image.fromarray(feather).getbbox()
    left, top, right, bottom = box
    height = bottom - top
    joined = Image.new("RGBA", (right - left, height * 2))
    joined.paste(tree.crop(box), (0, 0))
    coverage = Image.new("RGBA", (right - left, height), (0, 0, 0, 255))
    coverage.putalpha(mask.crop(box))
    _, g, b, a = coverage.split()
    coverage = Image.merge("RGBA", (Image.fromarray(feather).crop(box), g, b, a))
    joined.paste(coverage, (0, height))
    data = io.BytesIO()
    joined.save(data, format="PNG", compress_level=6)
    return struct.pack("<HH", left, top) + data.getvalue()


def read_rgb(capture):
    ok, frame = capture.read()
    if not ok:
        raise ValueError("Source video ended before the approved frame range")
    return cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)


def encode_clip(root, entry, source_root, crop_box, key_video):
    approved = entry["selected_frames"]
    count = entry["frame_count"]
    if count < 2 or entry["fps"] != 24 or approved != list(range(approved[0], approved[0] + count)):
        raise ValueError(f"Unexpected manifest entry: {entry['id']}")
    capture = cv2.VideoCapture(str(source_root / entry["source_rel_path"]))
    frames = root / entry["frames_dir"]
    chunks = []
    offsets = []
    offset = 0
    try:
        if not capture.isOpened() or capture.get(cv2.CAP_PROP_FPS) != float(entry["fps"]):
            raise ValueError(f"Could not open video at expected frame rate: {entry['id']}")
        reference = key_video["compute_clip_reference"]([read_rgb(capture) for _ in range(10)])
        capture.set(cv2.CAP_PROP_POS_FRAMES, approved[0])
        for index in range(count):
            rgb = read_rgb(capture)
            with Image.open(frames / f"mask_{index:03d}.png") as approved_mask:
                has_actor = approved_mask.getbbox() is not None
            if index in (0, count - 1) and has_actor:
                raise ValueError(f"Visit needs a clean frame at both ends: {entry['id']}")
            data = b""
            if has_actor:
                tree, mask, _ = key_video["process_full_frame"](
                    rgb, reference, entry["route"] == "R0"
                )
                data = patch_bytes(tree, mask, crop_box)
            if has_actor and not data:
                raise ValueError(f"Missing high-resolution patch: {entry['id']} #{index}")
            offset += len(data)
            offsets.append(offset)
            chunks.append(data)
    finally:
        capture.release()
    return struct.pack(f"<{count + 1}I", count, *offsets) + b"".join(chunks)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("export_dir", type=Path)
    parser.add_argument("output_dir", type=Path)
    parser.add_argument("--source-root", type=Path)
    parser.add_argument(
        "--reuse-packed-clips", action="store_true",
        help="Treat export_dir as a directory containing approved lower, middle and upper .visit files.",
    )
    args = parser.parse_args()
    if args.reuse_packed_clips:
        outputs = {
            name: (args.export_dir / f"{name}.visit").read_bytes() for name in CLIPS
        }
    else:
        manifest = json.loads((args.export_dir / "manifest.json").read_text(encoding="utf-8"))
        by_id = {clip["id"]: clip for clip in manifest["clips"]}
        source_root = args.source_root or Path(manifest["source_root"])
        key_video = runpy.run_path(str(args.export_dir / "build_long_visits_review.py"))
        crop_box = tuple(manifest["native_crop_box_720p"])
        cv2.setNumThreads(1)
        with ThreadPoolExecutor(max_workers=len(CLIPS)) as pool:
            tasks = {
                name: pool.submit(encode_clip, args.export_dir, by_id[clip], source_root, crop_box, key_video)
                for name, clip in CLIPS.items()
            }
            outputs = {name: task.result() for name, task in tasks.items()}

    args.output_dir.mkdir(parents=True, exist_ok=True)
    pack = args.output_dir / PACK_NAME
    pending = pack.with_suffix(".tmp")
    digest = hashlib.sha256()
    with pending.open("wb") as target:
        def append(chunk):
            target.write(chunk)
            digest.update(chunk)

        append(PACK_MAGIC)
        append(struct.pack("<I", len(outputs)))
        for data in outputs.values():
            append(struct.pack("<I", len(data)))
            append(data)
    pending.replace(pack)
    checksum = pack.with_name(PACK_NAME + ".sha256")
    checksum.write_text(f"{digest.hexdigest()}  {PACK_NAME}\n", encoding="ascii")
    print(f"{pack.name}: {pack.stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
