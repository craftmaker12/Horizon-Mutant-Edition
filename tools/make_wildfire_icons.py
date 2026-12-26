#!/usr/bin/env python3
"""Draws the Wildfire's 16x16 item icons. Deterministic: run again after
editing and commit the PNGs."""
from pathlib import Path
from PIL import Image

OUT = Path(__file__).resolve().parents[1] / 'crates/horizon-client/mutant-content/assets/mutant/textures/item'
PALETTE = {
    'k': (58, 26, 12, 255), 'g': (232, 164, 40, 255), 'y': (255, 232, 96, 255),
    'o': (255, 106, 16, 255), 'r': (176, 44, 12, 255), 'b': (90, 58, 50, 255),
}
ICONS = {
    'wildfire_crown': [
        '', '', '.......kk.......', '......kyyk......', '......kygk......',
        '..kk..kggk..kk..', '.kyyk.kggk.kyyk.', '.kggk.kggk.kggk.', '.kgggkggggkgggk.',
        '.kggggggggggggk.', '.kgoogyooygoogk.', '.kgrrgoroogrrgk.', '.kggggggggggggk.',
        '..kkkkkkkkkkkk..',
    ],
    'blazing_core': [
        '', '.......o........', '......oo....o...', '....o.kkkk.oo...', '....okooooko....',
        '...kooyyyyook...', '..koyyyyyyyyok..', '..koyyggggyyok..', '.okoyyggggyyoko.',
        '..koyyyyyyyyok..', '..krooyyyyoork..', '...krooooorrk...', '....krrrrrrk....',
        '.....kkkkkk.....',
    ],
    'wildfire_spawn_egg': [
        '', '......kkkk......', '.....kggggk.....', '....kgyygggk....', '....kgybbggk....',
        '...kggggbbggk...', '...kbbggggggk...', '..kgbbgggoobgk..', '..kggggggoobgk..',
        '..kgoobggggggk..', '..kgoobbgggbgk..', '...kggggggbbk...', '....kkggggkk....',
        '......kkkk......',
    ],
}
for name, rows in ICONS.items():
    image = Image.new('RGBA', (16, 16))
    for y, row in enumerate(rows):
        for x, c in enumerate(row):
            if c != '.':
                image.putpixel((x, y), PALETTE[c.lower()])
    image.save(OUT / f'{name}.png', optimize=True)
