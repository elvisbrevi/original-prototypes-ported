"""Build the museum's original, caps-only display faces. Requires fonttools and shapely."""
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from shapely import LineString, affinity, box, unary_union
from shapely.geometry.polygon import orient

# Pen strokes on a 10 by 14 grid, measured down from the cap line.
LETTERS = {
    'A': '0,14 4,0 6,0 10,14/2,9 8,9',
    'B': '0,7 7,7 9,5 9,2 7,0 0,0 0,14 8,14 10,12 10,9 8,7 6,7',
    'C': '10,2 8,0 3,0 0,3 0,11 3,14 8,14 10,12',
    'D': '0,0 6,0 10,4 10,10 6,14 0,14 0,0',
    'E': '9,0 0,0 0,14 9,14/0,7 7,7',
    'F': '9,0 0,0 0,14/0,7 7,7',
    'G': '10,2 8,0 3,0 0,3 0,11 3,14 8,14 10,12 10,8 6,8',
    'H': '0,0 0,14/10,0 10,14/0,7 10,7',
    'I': '0,0 6,0/3,0 3,14/0,14 6,14',
    'J': '2,0 9,0 9,11 6,14 2,14 0,12 0,10',
    'K': '0,0 0,14/0,9 9,0/4,5 10,14',
    'L': '0,0 0,14 9,14',
    'M': '0,14 0,0 1,0 6,8 11,0 12,0 12,14',
    'N': '0,14 0,0 1,0 9,14 10,14 10,0',
    'O': '3,0 7,0 10,3 10,11 7,14 3,14 0,11 0,3 3,0',
    'P': '0,14 0,0 8,0 10,2 10,6 8,8 0,8',
    'Q': '3,0 7,0 10,3 10,11 7,14 3,14 0,11 0,3 3,0/6,10 11,15',
    'R': '0,14 0,0 8,0 10,2 10,5 8,7 0,7/5,7 10,14',
    'S': '10,1 8,0 2,0 0,2 0,5 2,7 8,7 10,9 10,12 8,14 2,14 0,13',
    'T': '0,0 10,0/5,0 5,14',
    'U': '0,0 0,11 3,14 7,14 10,11 10,0',
    'V': '0,0 4,14 6,14 10,0',
    'W': '0,0 2,14 3,14 7,6 11,14 12,14 14,0',
    'X': '0,0 10,14/10,0 0,14',
    'Y': '0,0 5,7 10,0/5,7 5,14',
    'Z': '0,0 10,0 0,14 10,14',
    '0': '3,0 7,0 10,3 10,11 7,14 3,14 0,11 0,3 3,0',
    '1': '0,3 4,0 4,14/0,14 8,14',
    '2': '0,2 2,0 8,0 10,2 10,5 0,13 0,14 10,14',
    '3': '0,1 2,0 8,0 10,2 10,5 8,7 4,7/8,7 10,9 10,12 8,14 2,14 0,13',
    '4': '8,14 8,0 6,0 0,9 0,10 11,10',
    '5': '10,0 0,0 0,6 8,6 10,8 10,12 8,14 2,14 0,13',
    '6': '9,1 7,0 3,0 0,3 0,12 2,14 8,14 10,12 10,8 8,6 3,6 0,9',
    '7': '0,0 10,0 3,14',
    '8': '2,7 0,5 0,2 2,0 8,0 10,2 10,5 8,7 2,7 0,9 0,12 2,14 8,14 10,12 10,9 8,7',
    '9': '1,13 3,14 7,14 10,11 10,2 8,0 2,0 0,2 0,6 2,8 7,8 10,5',
    '!': '0,0 0,8/0,13 0,14', ':': '0,4 0,5/0,12 0,13',
    '.': '0,13 0,14', '+': '0,7 8,7/4,3 4,11', '-': '0,7 7,7', '/': '0,14 7,0',
}

# width, pen radius, forward slope, stroke ends, joints
FACES = {
    'da-car':                   (0.83, 1.78, 0.23, 'square', 'bevel'),
    'iman':                     (1.00, 1.78, 0.00, 'round', 'round'),
    'proyecto-nutria':          (0.93, 1.60, 0.07, 'round', 'round'),
    'go-ball':                  (1.07, 1.43, 0.11, 'round', 'bevel'),
    'the-electric-eel-attack':  (0.92, 1.51, 0.16, 'square', 'mitre'),
    'super-happy-jump':         (0.82, 1.65, 0.00, 'square', 'mitre'),
    'one-button-prototype':     (0.95, 1.53, 0.00, 'square', 'bevel'),
    'the-meaning-of-christmas': (0.89, 1.35, 0.07, 'round', 'mitre'),
    'que-no-caiga':             (0.88, 1.82, 0.16, 'round', 'round'),
    'retro-penal':              (0.74, 1.85, 0.00, 'square', 'bevel'),
    'neuro-battle':             (1.14, 1.41, 0.00, 'round', 'mitre'),
}


def outline(text, slug):
    width, weight, slope, cap, join = FACES[slug]
    parts = []
    for stroke in text.split('/'):
        points = [(float(x), 14 - float(y)) for x, y in
                  (pair.split(',') for pair in stroke.split())]
        parts.append(LineString(points).buffer(weight, quad_segs=4,
                     cap_style=cap, join_style=join, mitre_limit=1.4))
        if slug in ('super-happy-jump', 'the-meaning-of-christmas'):
            for x, y in (points[0], points[-1]):
                if y in (0, 14):
                    parts.append(box(x-2.8, y-weight, x+2.8, y+weight))
    shape = unary_union(parts)
    if slug in ('iman', 'que-no-caiga', 'proyecto-nutria'):
        shape = shape.buffer(0.8, quad_segs=3).buffer(-0.8, quad_segs=3)
    shape = affinity.affine_transform(shape, [width*44, slope*44, 0, 44, 0, 80])
    left, _, right, _ = shape.bounds
    pen = TTGlyphPen(None)
    for piece in getattr(shape, 'geoms', [shape]):
        poly = orient(piece, sign=-1.)
        for ring in [poly.exterior, *poly.interiors]:
            pts = [(round(x-left)+43, round(y)) for x, y in ring.coords]
            pen.moveTo(pts[0])
            for pt in pts[1:-1]:
                pen.lineTo(pt)
            pen.closePath()
    return pen.glyph(), (round(right-left)+86, 43)


def build(slug):
    glyphs = {'.notdef': TTGlyphPen(None).glyph(), 'space': TTGlyphPen(None).glyph()}
    metrics = dict.fromkeys(glyphs, (330, 0))
    cmap = {32: 'space'}
    for ch, path in LETTERS.items():
        name = f'uni{ord(ch):04X}'
        glyphs[name], metrics[name] = outline(path, slug)
        cmap[ord(ch)] = name
    family = 'Museum ' + slug.replace('-', ' ').title()
    font = FontBuilder(1000, isTTF=True)
    font.setupGlyphOrder(list(glyphs))
    font.setupCharacterMap(cmap)
    font.setupGlyf(glyphs)
    font.setupHorizontalMetrics(metrics)
    font.setupHorizontalHeader(ascent=840, descent=-160)
    font.setupNameTable(dict(familyName=family, styleName='Display',
                            fullName=family+' Display', psName=family.replace(' ', '')+'-Display'))
    font.setupOS2(sTypoAscender=840, sTypoDescender=-160, usWinAscent=840, usWinDescent=160)
    font.setupPost()
    font.setupMaxp()
    font.font.recalcTimestamp = False
    font.font['head'].created = font.font['head'].modified = 3848860800
    folder = Path(__file__).resolve().parents[1] / 'games/coleccion/assets/display'
    folder.mkdir(exist_ok=True)
    font.save(folder / (slug+'.ttf'))


if __name__ == '__main__':
    for key in FACES:
        build(key)
