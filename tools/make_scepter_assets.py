#!/usr/bin/env python3
"""The Ancient Mutant Scepter: its held 3D model and palette, and, given the
reference picture, its 32x32 icon."""
import json
import sys
from pathlib import Path
from PIL import Image

ASSETS = Path(__file__).resolve().parents[1] / 'crates/horizon-client/mutant-content/assets/mutant'
NAME = 'ancient_scepter'


def icon(reference):
    image = Image.open(reference).convert('RGB')
    background = image.getpixel((4, 4))
    lit = image.point(lambda v: v)
    mask = Image.new('L', image.size)
    mask.putdata([255 if sum(abs(a - b) for a, b in zip(p, background)) > 40 else 0 for p in lit.getdata()])
    x0, y0, x1, y1 = mask.getbbox()
    side = max(x1 - x0, y1 - y0)
    cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
    box = (cx - side // 2, cy - side // 2, cx + side // 2, cy + side // 2)
    small = image.crop(box).resize((32, 32), Image.BOX).convert('RGBA')
    alpha = mask.crop(box).resize((32, 32), Image.BOX)
    for y in range(32):
        for x in range(32):
            r, g, b, _ = small.getpixel((x, y))
            a = alpha.getpixel((x, y))
            if a < 70:
                small.putpixel((x, y), (0, 0, 0, 0))
            else:
                # Take the dark backdrop back out of partly covered pixels.
                k = a / 255
                fix = lambda c, bg: max(0, min(255, round((c - bg * (1 - k)) / k)))
                small.putpixel((x, y), (fix(r, background[0]), fix(g, background[1]), fix(b, background[2]), 255))
    small.save(ASSETS / f'textures/item/{NAME}.png', optimize=True)


COLOURS = {'iron': (78, 66, 100), 'iron_dark': (44, 38, 58), 'bone': (206, 178, 136), 'bone_dark': (146, 116, 84),
           'red': (222, 28, 68), 'red_dark': (110, 10, 46), 'teal': (18, 168, 170), 'purple': (146, 56, 210)}


def palette():
    """One 4x4 swatch a colour in a 16x16 sheet; returns each swatch's UV."""
    sheet = Image.new('RGBA', (16, 16))
    uv = {}
    for i, (name, rgb) in enumerate(COLOURS.items()):
        x, y = i % 4 * 4, i // 4 * 4
        for dx in range(4):
            for dy in range(4):
                shade = 18 if (dx, dy) in ((0, 0), (1, 1)) else -18 if (dx + dy) >= 5 else 0
                sheet.putpixel((x + dx, y + dy), tuple(max(0, min(255, c + shade)) for c in rgb) + (255,))
        uv[name] = [x, y, x + 4, y + 4]
    sheet.save(ASSETS / f'textures/item/{NAME}_3d.png', optimize=True)
    return uv


def model():
    uv = palette()
    elements = []

    def box(colour, x, y, z, w, h, d, glow=False):
        element = {'from': [x, y, z], 'to': [x + w, y + h, z + d],
                   'faces': {f: {'uv': uv[colour], 'texture': '#p'}
                             for f in ('north', 'south', 'east', 'west', 'up', 'down')}}
        if glow:
            element['light_emission'] = 15
        elements.append(element)

    # The spike at the foot.
    box('iron_dark', 7.5, -12, 7.5, 1, 3, 1)
    box('iron', 6.5, -9, 7, 3, 2, 2)
    box('bone', 6.8, -7, 6.8, 2.4, 1.5, 2.4)
    # The long shaft, banded red and teal.
    for i in range(20):
        colour = ('iron_dark', 'red', 'iron', 'teal')[i % 4]
        box(colour, 7.1, -5.5 + i * 1.2, 7.1, 1.8, 1.2, 1.8, glow=colour in ('red', 'teal'))
    box('bone_dark', 6.6, 18.5, 6.6, 2.8, 1.5, 2.8)
    # Hooks under the head.
    box('bone_dark', 4.5, 19, 7.2, 2.2, 1.2, 1.6)
    box('bone', 4, 20.2, 7.2, 1.2, 1.8, 1.6)
    box('bone_dark', 9.3, 19, 7.2, 2.2, 1.2, 1.6)
    box('bone', 10.8, 20.2, 7.2, 1.2, 1.8, 1.6)
    # The iron cradle.
    box('iron', 5, 20, 6.8, 6, 2, 2.4)
    box('iron', 3.8, 21.5, 7, 1.6, 6, 2)
    box('iron', 10.6, 21.5, 7, 1.6, 6, 2)
    # The heart crystal.
    box('red_dark', 5.6, 22.2, 6.2, 4.8, 5, 3.6, glow=True)
    box('red', 6.6, 23, 5.8, 2, 3, 4.4, glow=True)
    box('purple', 8.6, 25.4, 5.9, 1.2, 1.2, 4.2, glow=True)
    box('purple', 6.2, 22.6, 5.9, 1, 1, 4.2, glow=True)
    # The two horns curving over it.
    for side, mirror in ((-1, False), (1, True)):
        for x, y, w, h, colour in ((2.4, 25, 1.6, 3, 'bone_dark'), (2.8, 28, 1.5, 2, 'bone'),
                                   (3.8, 29.6, 2, 1.4, 'bone'), (2.4, 30, 1, 2, 'bone')):
            box(colour, 16 - x - w if mirror else x, y, 7.2, w, h, 1.6)
    hand = {'rotation': [0, -90, 0], 'translation': [0, 3, 1], 'scale': [0.85, 0.85, 0.85]}
    first = {'rotation': [0, -90, 15], 'translation': [1.5, 2, 1], 'scale': [0.6, 0.6, 0.6]}
    return {'textures': {'p': f'mutant:item/{NAME}_3d', 'particle': f'mutant:item/{NAME}_3d'},
            'elements': elements,
            'display': {'thirdperson_righthand': hand, 'thirdperson_lefthand': hand,
                        'firstperson_righthand': first, 'firstperson_lefthand': first,
                        'head': {'translation': [0, 12, 0]}}}


def write(path, value):
    (ASSETS / path).write_text(json.dumps(value, indent=2) + '\n')


if __name__ == '__main__':
    if len(sys.argv) > 1:
        icon(sys.argv[1])
    write(f'models/item/{NAME}_3d.json', model())
    write(f'models/item/{NAME}.json', {'parent': 'minecraft:item/generated',
                                        'textures': {'layer0': f'mutant:item/{NAME}'}})
    write(f'items/{NAME}.json', {'model': {
        'type': 'minecraft:select', 'property': 'minecraft:display_context',
        'cases': [{'when': ['gui', 'ground', 'fixed'],
                   'model': {'type': 'minecraft:model', 'model': f'mutant:item/{NAME}'}}],
        'fallback': {'type': 'minecraft:model', 'model': f'mutant:item/{NAME}_3d'}}})
