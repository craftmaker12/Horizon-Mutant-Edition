#!/usr/bin/env python3
"""Draws the mutants' 16x16 material textures (grayscale, tinted per cube in
game). Deterministic: run again after editing and commit the PNGs."""
import random
from pathlib import Path
from PIL import Image

OUT = Path(__file__).resolve().parents[1] / 'crates/horizon-client/mutant-content/assets/mutant/textures/item'


def make(name, shade):
    rng = random.Random(name)
    image = Image.new('RGBA', (16, 16))
    for y in range(16):
        for x in range(16):
            v = max(0, min(255, shade(x, y, rng)))
            image.putpixel((x, y), (v, v, v, 255))
    image.save(OUT / f'mat_{name}.png', optimize=True)


# Mottled skin with darker pores.
make('skin', lambda x, y, r: r.choice([255, 236, 236, 218, 218, 196]) - (40 if r.random() < 0.05 else 0))
# Bone: pale with a few cracks running down.
make('bone', lambda x, y, r: (150 if (x + y // 3) % 7 == 0 and y % 5 else r.choice([255, 244, 232, 220])))
# Woven cloth.
make('cloth', lambda x, y, r: (232 if (x + y) % 2 else 198) - (50 if r.random() < 0.06 else 0) + r.randrange(0, 20))
# Bevelled plate with rivets.
make('plate', lambda x, y, r: 255 if x % 8 == 0 or y % 8 == 0 else 140 if x % 8 == 7 or y % 8 == 7
     else 250 if (x % 8, y % 8) in ((2, 2), (5, 5)) else r.choice([212, 204, 196]))
# Overlapping scales.
make('scale', lambda x, y, r: [150, 196, 232, 255][(y + (2 if (x // 4) % 2 else 0)) % 4] - r.randrange(0, 24))
# Void-black hide: mostly flat with bright motes.
make('void', lambda x, y, r: 255 if r.random() < 0.04 else r.choice([200, 186, 170]))
# Glow: smooth and bright.
make('glow', lambda x, y, r: 255 if (x % 4 in (1, 2) and y % 4 in (1, 2)) else 228)
