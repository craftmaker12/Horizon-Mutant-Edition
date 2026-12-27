#!/usr/bin/env python3
"""Writes the gear of the Mutant Edition: item definitions, models, recipes,
tags, icons and armour layers. Deterministic: run again and commit."""
import json
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parents[1] / 'crates/horizon-client/mutant-content'
ASSETS, DATA = ROOT / 'assets/mutant', ROOT / 'data/mutant'
written = []


def out(path):
    path.parent.mkdir(parents=True, exist_ok=True)
    written.append(path.relative_to(ROOT).as_posix())
    return path


def dump(path, value):
    out(path).write_text(json.dumps(value, indent=2) + '\n')


def shade(rgb, k):
    return tuple(max(0, min(255, int(c * k))) for c in rgb) + (255,)


EMERALD, SCULK = (48, 208, 104), (20, 72, 86)
STICK = (132, 96, 56)
SHAPES = {
    'sword': ['.............ooo', '............ommo', '...........ommmo', '..........ommmo.',
              '.........ommmo..', '........ommmo...', '..oo...ommmo....', '..oso.ommmo.....',
              '...osommmo......', '...osmmmo.......', '....ossso.......', '...shoosso......',
              '..sho..ooo......', '.sho............', 'oho.............', 'oo..............'],
    'pickaxe': ['................', '.....ooooo......', '...oommmmmoo....', '....oooooommo...',
                '..........ohmo..', '.........ohoomo.', '........oho.omo.', '.......oho..omo.',
                '......oho...omo.', '.....oho.....o..', '....oho.........', '...oho..........',
                '..oho...........', '.oho............', 'oho.............', 'oo..............'],
    'axe': ['................', '........oo......', '.......ommo.....', '......ommmmo....',
            '.....ommmmmho...', '......ooommhmo..', '.........ohmmo..', '........ohoommo.',
            '.......oho..oo..', '......oho.......', '.....oho........', '....oho.........',
            '...oho..........', '..oho...........', '.oho............', '.oo.............'],
    'shovel': ['................', '...........ooo..', '..........ommmo.', '.........ommmmo.',
               '........ommmmmo.', '.........ommmo..', '........ohomo...', '.......oho.o....',
               '......oho.......', '.....oho........', '....oho.........', '...oho..........',
               '..oho...........', '.oho............', 'oho.............', 'oo..............'],
    'helmet': ['', '', '', '....oooooooo....', '...ommmmmmmmo...', '..ommsmmmmsmmo..', '..ommmmmmmmmmo..',
               '..ommooooooomo..', '..omo......omo..', '..omo......omo..', '..ooo......ooo..'],
    'chestplate': ['', '.ooo......ooo...', 'ommmo....ommmo..', 'ommmmooooommmmo.', 'ommommmmmmommmo.',
                   'ooo.ommsmmo.ooo.', '....ommmmmo.....', '....ommsmmo.....', '....ommmmmo.....',
                   '....ommmmmo.....', '....ooooooo.....'],
    'leggings': ['', '...ooooooooo....', '...ommmsmmmo....', '...ommmmmmmo....', '...ommooommo....',
                 '...ommo.ommo....', '...ommo.ommo....', '...ommo.ommo....', '...ommo.ommo....',
                 '...ommo.ommo....', '...oooo.oooo....'],
    'boots': ['', '', '', '', '', '..oooo....oooo..', '..ommo....ommo..', '..ommo....ommo..', '..osmo....omso..',
              '.ommmo....ommmo.', 'ommmmo....ommmmo', 'oooooo....oooooo'],
    'bone': ['', '..........oo....', '.........ommo...', '.........omsmo..', '..........ommo..', '.........omoo...',
             '........omo.....', '.......omo......', '......omo.......', '.....omo........', '...oomo.........',
             '..ommo..........', '..omsmo.........', '...ommo.........', '....oo..........'],
    'heart': ['', '', '...ooo...ooo....', '..ommmo.ommmo...', '.omsmmmommmmmo..', '.ommmmmmmmmmmo..',
              '.ommmmsmmmmmmo..', '..ommmmmmmsmo...', '...ommmmmmmo....', '....ommmmmo.....', '.....ommmo......',
              '......omo.......', '.......o........'],
    'note': ['', '...oooooooo.....', '...ommmmmmoo....', '...ommmmmmomo...', '...omsssssmmo...', '...ommmmmmmmo...',
             '...omssssssmo...', '...ommmmmmmmo...', '...omsssssmmo...', '...ommmmmmmmo...', '...omssssmmmo...',
             '...ommmmmmmmo...', '...oooooooooo...'],
}


def icon(name, shape, rgb, accent=None):
    colours = {'m': shade(rgb, 1.0), 's': shade(accent or rgb, 1.0 if accent else 1.35),
               'o': shade(rgb, 0.35), 'h': STICK + (255,)}
    image = Image.new('RGBA', (16, 16))
    for y, row in enumerate(SHAPES[shape]):
        for x, c in enumerate(row[:16]):
            if c in colours:
                image.putpixel((x, y), colours[c])
    image.save(out(ASSETS / f'textures/item/{name}.png'), optimize=True)


def item(name, shape, rgb, components=None, handheld=False, accent=None, stack=1, rarity=None):
    icon(name, shape, rgb, accent)
    dump(ASSETS / f'items/{name}.json', {'model': {'type': 'minecraft:model', 'model': f'mutant:item/{name}'}})
    dump(ASSETS / f'models/item/{name}.json', {
        'parent': 'minecraft:item/handheld' if handheld else 'minecraft:item/generated',
        'textures': {'layer0': f'mutant:item/{name}'}})
    body = {'minecraft:item_model': f'mutant:{name}', 'minecraft:item_name': {'translate': f'item.mutant.{name}'}}
    body.update(components or {})
    value = {'template': template(name), 'components': body}
    if stack:
        value['max_stack_size'] = stack
    if rarity:
        value['rarity'] = rarity
    dump(DATA / f'horizon/item/{name}.json', value)


def template(name):
    for tool in ('sword', 'pickaxe', 'axe', 'shovel'):
        if name == f'emerald_{tool}':
            return f'minecraft:iron_{tool}'
    return 'minecraft:paper'


def mod(kind, name, amount, slot):
    return {'type': f'minecraft:{kind}', 'id': f'mutant:{name}_{kind}', 'amount': amount,
            'operation': 'add_value', 'slot': slot}


def recipe(name, pattern, key, result=None):
    dump(DATA / f'recipe/{name}.json', {'type': 'minecraft:crafting_shaped', 'category': 'equipment',
                                        'pattern': pattern, 'key': key,
                                        'result': {'id': result or f'mutant:{name}'}})


ARMOUR = {'helmet': 'head', 'chestplate': 'chest', 'leggings': 'legs', 'boots': 'feet'}
PATTERNS = {'helmet': ['EEE', 'E E'], 'chestplate': ['E E', 'EEE', 'EEE'],
            'leggings': ['EEE', 'E E', 'E E'], 'boots': ['E E', 'E E']}

# Emerald: a little better than iron, under diamond.
for piece, armour, uses in (('helmet', 3, 264), ('chestplate', 7, 384), ('leggings', 5, 360), ('boots', 2, 312)):
    name, slot = f'emerald_{piece}', ARMOUR[piece]
    item(name, piece, EMERALD, {
        'minecraft:max_damage': uses, 'minecraft:damage': 0,
        'minecraft:equippable': {'slot': slot, 'asset_id': 'mutant:emerald'},
        'minecraft:enchantable': {'value': 14},
        'minecraft:repairable': {'items': 'minecraft:emerald'},
        'minecraft:attribute_modifiers': [mod('armor', name, armour, slot), mod('armor_toughness', name, 1.0, slot),
                                          mod('luck', name, 0.25, slot)]})
    recipe(name, PATTERNS[piece], {'E': 'minecraft:emerald'})

TOOLS = {'sword': (5.5, -2.4, ['E', 'E', 'S']), 'pickaxe': (3.5, -2.8, ['EEE', ' S ', ' S ']),
         'axe': (8.0, -3.0, ['EE', 'ES', ' S']), 'shovel': (4.0, -3.0, ['E', 'S', 'S'])}
for tool, (damage, speed, pattern) in TOOLS.items():
    name = f'emerald_{tool}'
    parts = {'minecraft:max_damage': 750, 'minecraft:enchantable': {'value': 16},
             'minecraft:repairable': {'items': 'minecraft:emerald'},
             'minecraft:attribute_modifiers': [
                 {'type': 'minecraft:attack_damage', 'id': 'minecraft:base_attack_damage', 'amount': damage,
                  'operation': 'add_value', 'slot': 'mainhand'},
                 {'type': 'minecraft:attack_speed', 'id': 'minecraft:base_attack_speed', 'amount': speed,
                  'operation': 'add_value', 'slot': 'mainhand'}]}
    if tool != 'sword':
        parts['minecraft:tool'] = {'rules': [
            {'blocks': '#minecraft:incorrect_for_iron_tool', 'correct_for_drops': False},
            {'blocks': f'#minecraft:mineable/{tool}', 'speed': 7.0, 'correct_for_drops': True}],
            'damage_per_block': 1}
    item(name, tool, EMERALD, parts, handheld=True)
    recipe(name, pattern, {k: v for k, v in (('E', 'minecraft:emerald'), ('S', 'minecraft:stick'))})

# Sculk Titan: above netherite.
TITAN = {'helmet': (4, 500, ['OSO', 'O O']), 'chestplate': (9, 720, ['O O', 'OSO', 'OOO']),
         'leggings': (7, 660, ['OSO', 'O O', 'O O']), 'boots': (4, 580, ['S O', 'O O'])}
for piece, (armour, uses, pattern) in TITAN.items():
    name, slot = f'sculk_titan_{piece}', ARMOUR[piece]
    item(name, piece, SCULK, {
        'minecraft:max_damage': uses, 'minecraft:damage': 0,
        'minecraft:equippable': {'slot': slot, 'asset_id': 'mutant:sculk_titan'},
        'minecraft:enchantable': {'value': 18},
        'minecraft:repairable': {'items': 'mutant:sculk_heart'},
        'minecraft:damage_resistant': {'types': '#minecraft:is_fire'},
        'minecraft:attribute_modifiers': [
            mod('armor', name, armour, slot), mod('armor_toughness', name, 4.0, slot),
            mod('knockback_resistance', name, 0.2, slot), mod('max_health', name, 2.0, slot)]},
        accent=(90, 240, 230), rarity='epic')
    recipe(name, pattern, {'S': ['mutant:sculk_heart', 'mutant:echo_core'], 'O': 'minecraft:obsidian'})

item('brute_remains', 'heart', (96, 132, 64), stack=64, rarity='rare')
item('mutant_bone', 'bone', (222, 214, 180), stack=64, rarity='rare')
item('sculk_heart', 'heart', SCULK, accent=(90, 240, 230), stack=64, rarity='epic')
item('mutant_dragon_heart', 'heart', (120, 30, 170), accent=(255, 90, 220), stack=16, rarity='epic',
     components={'minecraft:enchantment_glint_override': True})
NOTES = {
    'lab_note_1': ['Day 41. Subject B no longer fits its cell.', 'It learned to open the iron door.'],
    'lab_note_2': ['The skeleton keeps counting its own ribs.', 'Three arrows at once. Never stand still.'],
    'lab_note_3': ['Something below the deep city hears us.', 'Its heart would make armor nothing breaks.'],
}
for name, lines in NOTES.items():
    item(name, 'note', (226, 214, 176), {'minecraft:lore': [{'text': line} for line in lines]},
         accent=(90, 70, 50), stack=16)

recipe('hulk_hammer', ['RRR', ' S ', ' S '], {'R': 'mutant:brute_remains', 'S': 'minecraft:stick'})
recipe('ribcage_bow', [' BT', 'B T', ' BT'], {'B': 'mutant:mutant_bone', 'T': 'minecraft:string'})

# Armour layers in the humanoid layout (64x32).
def layer(rgb, accent, folder, name):
    image = Image.new('RGBA', (64, 32))

    def fill(x0, y0, x1, y1):
        for y in range(y0, y1):
            for x in range(x0, x1):
                edge = x in (x0, x1 - 1) or y in (y0, y1 - 1)
                k = 0.55 if edge else 1.0 + ((x * 7 + y * 13) % 5 - 2) * 0.07
                image.putpixel((x, y), shade(rgb, k))

    def gem(x, y):
        for dx in (0, 1):
            for dy in (0, 1):
                image.putpixel((x + dx, y + dy), accent + (255,))

    if folder == 'humanoid':
        fill(8, 0, 24, 8)
        for x in range(0, 32, 8):
            fill(x, 8, x + 8, 16)
        for y in range(11, 16):
            for x in range(9, 15):
                image.putpixel((x, y), (0, 0, 0, 0))
        gem(11, 9)
        fill(20, 16, 36, 20)
        for x0, x1 in ((16, 20), (20, 28), (28, 32), (32, 40)):
            fill(x0, 20, x1, 32)
        gem(23, 23)
        fill(44, 16, 52, 20)
        for x in range(40, 56, 4):
            fill(x, 20, x + 4, 27)
        fill(8, 16, 12, 20)
        for x in range(0, 16, 4):
            fill(x, 26, x + 4, 32)
    else:
        fill(4, 16, 8, 20)
        for x in range(0, 16, 4):
            fill(x, 20, x + 4, 29)
        for x0, x1 in ((16, 20), (20, 28), (28, 32), (32, 40)):
            fill(x0, 27, x1, 32)
        gem(23, 28)
    image.save(out(ASSETS / f'textures/entity/equipment/{folder}/{name}.png'), optimize=True)


for name, rgb, accent in (('emerald', EMERALD, (220, 255, 225)), ('sculk_titan', SCULK, (90, 240, 230))):
    for folder in ('humanoid', 'humanoid_leggings'):
        layer(rgb, accent, folder, name)
    dump(ASSETS / f'equipment/{name}.json', {'layers': {
        kind: [{'texture': f'mutant:{name}'}] for kind in ('humanoid', 'humanoid_leggings')}})

# Vanilla's tags, so enchanting and armour rules know the pieces.
TAGS = {'swords': ['sword'], 'pickaxes': ['pickaxe'], 'axes': ['axe'], 'shovels': ['shovel']}
for tag, (kind,) in TAGS.items():
    dump(ROOT / f'data/minecraft/tags/item/{tag}.json', {'values': [f'mutant:emerald_{kind}']})
for tag, piece in (('head_armor', 'helmet'), ('chest_armor', 'chestplate'), ('leg_armor', 'leggings'),
                   ('foot_armor', 'boots')):
    dump(ROOT / f'data/minecraft/tags/item/{tag}.json',
         {'values': [f'mutant:emerald_{piece}', f'mutant:sculk_titan_{piece}']})

print('\n'.join(written))
