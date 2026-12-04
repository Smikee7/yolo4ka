"""Run inside Blender with the unmodified Red Squirrel.blend already open."""

import argparse
import json
import math
import sys
from pathlib import Path
import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Quaternion, Vector


def setup():
    scene = bpy.context.scene
    rig = bpy.data.objects["rig"]
    model = bpy.data.objects["LP_Squirrel"]
    for obj in list(scene.objects):
        if obj.type in {"MESH", "LIGHT", "VOLUME"} and obj.name not in {
            "LP_Squirrel",
            "Eyes.L",
            "Eyes.R",
        }:
            obj.hide_render = True
            obj.hide_viewport = True
    scene.render.use_sequencer = False
    scene.render.use_compositing = False
    scene.render.film_transparent = True
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 48
    scene.cycles.adaptive_threshold = 0.025
    scene.cycles.use_denoising = False
    scene.cycles.max_bounces = 3
    scene.render.resolution_x = 512
    scene.render.resolution_y = 400
    scene.render.resolution_percentage = 100
    scene.render.pixel_aspect_x = scene.render.pixel_aspect_y = 1
    scene.render.use_border = False
    scene.render.use_motion_blur = False
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "8"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0
    scene.view_settings.gamma = 1
    # Retain the groom guides, clumping, strand materials and painted coat.
    for ps, children, steps in zip(model.particle_systems, (44, 100, 1), (3, 4, 4)):
        ps.settings.rendered_child_count = children
        ps.settings.render_step = steps
    world = bpy.data.worlds.new("Overcast sky")
    world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    bg.inputs["Color"].default_value = (0.78, 0.85, 1, 1)
    bg.inputs["Strength"].default_value = 0.6
    scene.world = world
    for name, pos, size, power, color in [
        ("Window", (-0.53, -0.42, 0.85), 0.56, 23, (1, 0.94, 0.84)),
        ("Sky fill", (-0.3, 0.55, 0.42), 0.65, 8, (0.8, 0.89, 1)),
        ("Canopy rim", (0.39, 0.29, 0.62), 0.36, 16, (1, 0.91, 0.77)),
    ]:
        data = bpy.data.lights.new(name, "AREA")
        light = bpy.data.objects.new(name, data)
        scene.collection.objects.link(light)
        light.location = pos
        light.rotation_euler = (
            (Vector((0, 0, 0.085)) - light.location).to_track_quat("-Z", "Y").to_euler()
        )
        data.shape = "DISK"
        data.size, data.energy, data.color = size, power, color
    cam = bpy.data.objects.new("Profile", bpy.data.cameras.new("Profile"))
    scene.collection.objects.link(cam)
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = 0.49
    cam.data.clip_start = 0.01
    cam.data.dof.use_dof = False
    view = Vector((-0.99, -0.11, 0.095)).normalized()
    cam.rotation_euler = (-view).to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam
    return scene, rig, cam, view


# Coordinates are pixels of the original 597 x 720 spruce painting.
SCALE = 0.43  # native tree pixels per orthographic render pixel


def progress(frame, start, end):
    return min(1.0, max(0.0, (frame - start) / (end - start)))


def smooth(t):
    return t * t * (3 - 2 * t)


def offset(frame):
    air = progress(frame, 64, 99)
    t = smooth(air)
    return Vector((205 + 82 * t, 430 + 24 * t - 38 * math.sin(math.pi * air) ** 2))


def tail_overlap(rig, frame):
    # Filter the author's quaternion curves, with a larger delay toward the tip.
    action = rig.animation_data.action
    for i, name in enumerate(("tail_master", "tail.001", "tail.002", "tail.003", "tail.004")):
        bone = rig.pose.bones[name]
        curves = [
            action.fcurves.find(bone.path_from_id("rotation_quaternion"), index=j) for j in range(4)
        ]
        if any(c is None for c in curves):
            continue

        def at(t):
            return Quaternion([c.evaluate(max(1, t)) for c in curves]).normalized()

        lag = 0.6 + 0.7 * i
        bone.rotation_quaternion = at(frame - lag - 2).slerp(at(frame - lag + 2), 0.5)
    bpy.context.view_layer.update()


def contact(frame, limb, side):
    # A paw picking up to shorten the stance has an arched path between footholds.
    far = side == "L"
    if limb == "fore":
        if frame <= 62:
            step = progress(frame, 3 if far else 7, 16 if far else 20)
            t = smooth(step)
            start = Vector((202 + 3 * far, 421 - 2 * far))
            end = Vector((177 + 3 * far, 423 - 2 * far))
            goal = start.lerp(end, t)
            goal.y -= 9 * math.sin(math.pi * step) ** 2
            return goal, 1 - smooth(progress(frame, 49, 59))
        return Vector((363 + 4 * far, 449 - 2 * far)), smooth(progress(frame, 88, 96))
    if frame <= 74:
        return Vector((155 + 3 * far, 435 - 2 * far)), 1 - smooth(progress(frame, 64, 74))
    return Vector((327 + 3 * far, 465 - 2 * far)), smooth(progress(frame, 108, 120))


def seat_paws(frame, rig, cam, project, joint, world_origin):
    right = cam.rotation_euler.to_quaternion() @ Vector((1, 0, 0))
    up = cam.rotation_euler.to_quaternion() @ Vector((0, 1, 0))
    units = cam.data.ortho_scale / bpy.context.scene.render.resolution_x / SCALE

    def tree_position(digit, side):
        pixel = Vector(project(joint(f"DEF-{digit}_middle.002.{side}", "tail")))
        return offset(frame) + SCALE * (pixel - world_origin)

    locks = []
    for limb, digit, ik in (("hind", "r", "foot"), ("fore", "f", "hand")):
        for side in ("R", "L"):
            target, weight = contact(frame, limb, side)
            if weight <= 0:
                continue
            current = tree_position(digit, side)
            locks.append((limb, digit, side, ik, current.lerp(target, weight)))
    # Solve the screen-plane error on the actual distal toe, after evaluating the IK.
    for _ in range(5):
        for limb, digit, side, ik, target in locks:
            delta = target - tree_position(digit, side)
            bone = rig.pose.bones[f"{ik}_ik.{side}"]
            matrix = bone.matrix.copy()
            matrix.translation += rig.matrix_world.inverted().to_3x3() @ (
                (right * delta.x - up * delta.y) * units
            )
            bone.matrix = matrix
        bpy.context.view_layer.update()


def render_pose(scene, rig, frame, extra_controls=()):
    # Rendering builds a separate dependency graph. Write the overrides into a
    # temporary Action so both graphs evaluate the same digits and tail controls.
    toes = [
        rig.pose.bones[f"DEF-{digit}_middle.002.{side}"]
        for digit in ("r", "f")
        for side in ("R", "L")
    ]
    expected = [bone.tail.copy() for bone in toes]
    source = rig.animation_data.action
    posed = source.copy()
    for name in (
        "foot_ik.R",
        "foot_ik.L",
        "hand_ik.R",
        "hand_ik.L",
        "tail_master",
        "tail.001",
        "tail.002",
        "tail.003",
        "tail.004",
        *extra_controls,
    ):
        bone = rig.pose.bones[name]
        channel = "location" if "_ik" in name or name == "torso" else "rotation_quaternion"
        path = bone.path_from_id(channel)
        for axis, value in enumerate(getattr(bone, channel)):
            curve = posed.fcurves.find(path, index=axis)
            if curve is None:
                curve = posed.fcurves.new(path, index=axis)
            curve.keyframe_points.insert(frame, value, options={"FAST"})
            curve.update()
    rig.animation_data.action = posed
    scene.frame_set(frame)
    if any((bone.tail - pos).length > 0.00025 for bone, pos in zip(toes, expected)):
        raise RuntimeError(f"IK contact changed during render evaluation at source frame {frame}")
    bpy.ops.render.render(write_still=True)
    rig.animation_data.action = source
    bpy.data.actions.remove(posed)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--frames", type=int, nargs="+")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1 :])
    args.out.mkdir(parents=True, exist_ok=True)
    scene, rig, cam, view = setup()
    # Retime the moving part of Action. Skip the long original pause in the crouch.
    sequence = [
        1,
        3,
        6,
        9,
        12,
        15,
        18,
        21,
        30,
        42,
        49,
        52,
        55,
        58,
        61,
        64,
        67,
        70,
        73,
        76,
        80,
        84,
        88,
        92,
        96,
        100,
        104,
        108,
        112,
        116,
        120,
        124,
        128,
        132,
        136,
        140,
    ]
    for f in args.frames or sequence:
        scene.frame_set(f)
        tail_overlap(rig, f)

        def joint(name, end="head"):
            return rig.matrix_world @ getattr(rig.pose.bones[name], end)

        center = (joint("hips") + joint("head")) * 0.5
        center.y += 0.035
        center.z = 0.115
        cam.location = center + view
        bpy.context.view_layer.update()

        def project(p):
            uv = world_to_camera_view(scene, cam, p)
            return [uv.x * scene.render.resolution_x, (1 - uv.y) * scene.render.resolution_y]

        origin = Vector(project(Vector((0, 0, 0))))
        seat_paws(f, rig, cam, project, joint, origin)
        marks = {
            f"{limb}{side}": project(joint(f"DEF-{digit}_middle.002.{side}", "tail"))
            for limb, digit in (("hind", "r"), ("fore", "f"))
            for side in ("R", "L")
        }
        marks["hips"] = project(joint("hips"))
        marks["head"] = project(joint("head"))
        marks["tail"] = project(joint("DEF-tail.004", "tail"))
        marks["origin"] = project(Vector((0, 0, 0)))
        marks["placement"] = list(offset(f) - SCALE * origin)
        marks["scale"] = SCALE
        stem = args.out / f"source-{f:03}"
        stem.with_suffix(".json").write_text(json.dumps(marks))
        scene.render.filepath = str(stem.with_suffix(".png"))
        render_pose(scene, rig, f)


if __name__ == "__main__":
    main()
