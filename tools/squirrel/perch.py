"""Render waiting and acorn handling from the original rig's crouch and landing."""

import argparse
import json
import math
import sys
from pathlib import Path

import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Quaternion, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from render import SCALE, offset, progress, render_pose, seat_paws, setup, smooth, tail_overlap

CLIPS = {"feed-start": 22, "wait": 12, "feed-land": 22}


def acorn_part(name, size, color, roughness):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=12)
    obj = bpy.context.object
    obj.name = name
    obj.scale = size
    for polygon in obj.data.polygons:
        polygon.use_smooth = True
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    shader = material.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*color, 1)
    shader.inputs["Roughness"].default_value = roughness
    obj.data.materials.append(material)
    return obj


def render_clip(scene, rig, cam, view, nut, cap, clip, out, frames):
    eating = clip != "wait"
    frame = 140 if clip == "feed-land" else 49
    pose = rig.pose.bones
    camera_axes = cam.rotation_euler.to_quaternion()
    right = camera_axes @ Vector((1, 0, 0))
    up = camera_axes @ Vector((0, 1, 0))
    unit = cam.data.ortho_scale / scene.render.resolution_x
    eye_depth = camera_axes @ Vector((0, 0, 1))

    def joint(name, end="head"):
        return rig.matrix_world @ getattr(pose[name], end)

    def project(p):
        uv = world_to_camera_view(scene, cam, p)
        return Vector((uv.x * scene.render.resolution_x, (1 - uv.y) * scene.render.resolution_y))

    for i in frames:
        scene.frame_set(frame)
        t = i / 12
        if not eating:
            tail_overlap(rig, 49 - 4 * (1 - math.cos(t * math.tau)))
        center = (joint("hips") + joint("head")) * 0.5
        center.y += 0.035
        center.z = 0.115
        cam.location = center + view
        bpy.context.view_layer.update()
        origin = project(Vector((0, 0, 0)))

        lift = smooth(progress(i, 0, 6)) if eating else 0
        bite = (0.5 - 0.5 * math.cos((max(0, i - 6) / 8) * math.tau)) * lift
        if clip == "feed-land":
            # Settle the center of mass back over the hind feet as the forepaws lift.
            torso = pose["torso"]
            matrix = torso.matrix.copy()
            matrix.translation -= rig.matrix_world.inverted().to_3x3() @ (
                (right * 22 + up * 8) * (unit * lift)
            )
            torso.matrix = matrix
        pose["head"].rotation_quaternion @= Quaternion((1, 0, 0), (0.11 + 0.08 * bite) * lift)
        if not eating:
            pose["head"].rotation_quaternion @= Quaternion((0, 1, 0), 0.11 * math.sin(t * math.tau))
        pose["jaw_master"].rotation_quaternion @= Quaternion((1, 0, 0), 0.13 * bite)
        bpy.context.view_layer.update()
        seat_paws(frame, rig, cam, project, joint, origin)
        if eating and i > 0:
            nose = joint("DEF-nose")
            nose_pixel = project(nose)
            fore_center = (
                project(joint("DEF-f_middle.002.R", "tail"))
                + project(joint("DEF-f_middle.002.L", "tail"))
            ) * 0.5
            acorn_pixel = (fore_center - Vector((-1, 6))).lerp(
                nose_pixel + Vector((1, 20 - 3 * bite)), lift
            )
            acorn_delta = acorn_pixel - nose_pixel
            nut.location = (
                nose + (right * acorn_delta.x - up * acorn_delta.y) * unit + eye_depth * 0.004
            )
            cap.location = nut.location + up * 0.0047
            for side, sign in (("R", -1), ("L", 1)):
                toe = f"DEF-f_middle.002.{side}"
                bone = pose[f"hand_ik.{side}"]
                current = project(joint(toe, "tail"))
                grasp = acorn_pixel + Vector((sign * 2, 7))
                error = grasp - current
                matrix = bone.matrix.copy()
                matrix.translation += rig.matrix_world.inverted().to_3x3() @ (
                    (right * error.x - up * error.y) * unit
                )
                bone.matrix = matrix
        nut.hide_render = cap.hide_render = not eating or i == 0
        bpy.context.view_layer.update()
        stem = out / f"{clip}-{i:03}"
        placement = list(offset(frame) - SCALE * origin)
        marks = {
            "placement": placement,
            "scale": SCALE,
            **{
                f"{limb}{side}": list(project(joint(f"DEF-{digit}_middle.002.{side}", "tail")))
                for limb, digit in (("hind", "r"), ("fore", "f"))
                for side in ("R", "L")
            },
        }
        stem.with_suffix(".json").write_text(json.dumps(marks))
        scene.render.filepath = str(stem.with_suffix(".png"))
        render_pose(scene, rig, frame, ("head", "jaw_master", "torso"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--clip", choices=CLIPS)
    parser.add_argument("--frames", nargs="+", type=int)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1 :])
    args.out.mkdir(parents=True, exist_ok=True)
    scene, rig, cam, view = setup()
    # These clips contain small changes between frames and use the same source lighting.
    scene.cycles.samples = 24
    scene.cycles.adaptive_threshold = 0.045
    nut = acorn_part("Acorn", (0.0056, 0.0057, 0.0081), (0.23, 0.092, 0.03), 0.29)
    cap = acorn_part("Acorn cup", (0.0061, 0.0062, 0.0038), (0.12, 0.066, 0.031), 0.75)
    for clip in [args.clip] if args.clip else CLIPS:
        render_clip(
            scene, rig, cam, view, nut, cap, clip, args.out, args.frames or range(CLIPS[clip])
        )


if __name__ == "__main__":
    main()
