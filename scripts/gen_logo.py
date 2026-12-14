"""Generate every GearLite logo/icon file from one geometric description.

The mark is a "G" drawn as an aiming reticle and a gauge at the same time:
a ring broken at the top, left and bottom (like a crosshair), a short terminal
cut at 45 degrees, and a needle on a pivot that doubles as the bar of the G.

Usage (plain Python 3, no third-party packages):

    python scripts/gen_logo.py

Writes:
    assets/logo.svg          vector master
    assets/gearlite.ico      16-256 px (Start menu shortcut icon)
    assets/icon32.rgba       32x32 raw RGBA, top-down (window and tray icon)
    assets/icon64.rgba       64x64 raw RGBA, top-down (logo in the app's sidebar)
    docs/images/logo.png     256x256 (README)

Sizes up to 48 px come from the hand-tuned pixel grids in SMALL (whole-pixel ring,
gaps and bar, straight bar instead of the tapered needle, no margin) so they stay
sharp; 64 px and up use the vector design (tapered needle, pivot hole, small margin).
"""
import math
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# ------------------------------------------------------------------ design
# Units: the canvas is [-0.5, 0.5] x [-0.5, 0.5], origin at the centre, y up.
TILE_TOP = '#62A6FF'      # gradient start (top-left), next to the app accent #4C91FF
TILE_BOTTOM = '#3A62E8'   # gradient end (bottom-right)
GLYPH = '#FFFFFF'

LARGE = dict(
    margin=0.035,         # empty border around the tile
    tile_radius=0.215,    # corner radius, as a fraction of the tile side
    R=0.27,               # ring centre-line radius
    W=0.07,               # ring half thickness
    gap=0.05,             # width of the crosshair gaps
    corner=0.012,         # rounding of the ring segment corners
    terminal=45.0,        # angle (degrees) where the top terminal of the G is cut
    pivot=0.05,           # needle half width at the pivot
    tip=0.036,            # needle half width at the tip (also its rounded end)
    bar_gap=0.05,         # space between the needle and the end of the ring
    dot=0.078,            # pivot dot radius
    hole=0.4,             # pivot hole radius, as a fraction of the dot
    style='large',
)


# Hand-tuned pixel grids for small sizes, in pixels:
#   outer ring radius, ring thickness, bar thickness, gap width, gap shift, dot radius
# The canvas centre falls between pixels, so an even bar and a 2 px gap centred on
# an axis land on whole pixels. 32 px is exactly twice the 16 px grid (gaps shifted
# by 1 px): the app only embeds the 32 px image and Windows halves it for the tray
# and the title bar at 100 % scaling, so the halved copy must stay sharp too.
SMALL = {
    16: (6, 2, 2, 1, 0.5, 0.0),
    20: (8, 3, 2, 1, 0.5, 0.0),
    24: (9, 3, 2, 2, 0.0, 0.0),
    32: (12, 4, 4, 2, 1.0, 3.0),
    40: (14, 5, 4, 2, 0.0, 3.2),
    48: (16, 6, 6, 2, 0.0, 4.2),
}


def geometry(size):
    """Design values for one raster size (snapped to the pixel grid when small)."""
    if size >= 64:
        return dict(LARGE, shift=0.0)
    px = 1.0 / size
    outer, thick, bar, gap, shift, dot = SMALL[size]
    return dict(LARGE, style='small', margin=0.0, hole=0.0, tile_radius=0.22,
                R=(outer - thick / 2) * px, W=thick / 2 * px, tip=bar / 2 * px,
                gap=gap * px, bar_gap=gap * px, shift=shift * px,
                corner=min(0.6, gap / 3) * px, dot=dot * px)


def segments(g):
    """Ring pieces as (start_angle, end_angle, start_offset, end_offset): each piece
    keeps to the inside of its two cut lines, `offset` away from the line through
    the centre (positive = further into the gap)."""
    t = math.radians(g['terminal'])
    half, s = g['gap'] / 2, g['shift']
    # gap centres: top and bottom gaps move right by `shift`, the left gap moves up
    cuts = [(math.pi / 2, -s), (math.pi, -s), (1.5 * math.pi, s)]
    starts = [(t, 0.0)] + [(a, half + d) for a, d in cuts]
    ends = [(a, half - d) for a, d in cuts] + [(2 * math.pi, g['tip'] + g['bar_gap'])]
    return [(a0, a1, h0, h1) for (a0, h0), (a1, h1) in zip(starts, ends)]


# ------------------------------------------------------------------ signed distances
def clamp(x, lo, hi):
    return lo if x < lo else hi if x > hi else x


def sd_round_rect(x, y, hw, hh, r):
    qx = abs(x) - hw + r
    qy = abs(y) - hh + r
    return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r


def sd_circle(x, y, r):
    return math.hypot(x, y) - r


def sd_segment(x, y, R, W, a0, a1, h0, h1, rr):
    """Ring piece between two cut lines; each cut is a parallel-sided gap of half
    width h (inside of a0 is counter-clockwise of it, inside of a1 clockwise)."""
    d_ring = abs(math.hypot(x, y) - R) - (W - rr)
    da = (h0 + rr) - (-x * math.sin(a0) + y * math.cos(a0))
    db = (h1 + rr) - (x * math.sin(a1) - y * math.cos(a1))
    d_cut = max(da, db) if a1 - a0 <= math.pi else min(da, db)
    return (math.hypot(max(d_ring, 0.0), max(d_cut, 0.0))
            + min(max(d_ring, d_cut), 0.0) - rr)


def sd_needle(x, y, length, r0, r1):
    """Tapered capsule from (0, 0) radius r0 to (length, 0) radius r1."""
    qx, qy = abs(y), x
    b = (r0 - r1) / length
    a = math.sqrt(1.0 - b * b)
    k = -b * qx + a * qy
    if k < 0.0:
        return math.hypot(qx, qy) - r0
    if k > a * length:
        return math.hypot(qx, qy - length) - r1
    return qx * a + qy * b - r0


# ------------------------------------------------------------------ raster
def hex_rgb(s):
    s = s.lstrip('#')
    return tuple(int(s[i:i + 2], 16) / 255.0 for i in (0, 2, 4))


def tile_colour(x, y):
    # same gradient as the SVG: 75 % top-to-bottom, 25 % left-to-right
    t = clamp(0.5 - y, 0.0, 1.0) * 0.75 + clamp(x + 0.5, 0.0, 1.0) * 0.25
    a, b = hex_rgb(TILE_TOP), hex_rgb(TILE_BOTTOM)
    return tuple(p + (q - p) * t for p, q in zip(a, b))


def shapes(g, size):
    """(signed distance, colour) layers, back to front."""
    hs = 0.5 - g['margin']
    tile_r = g['tile_radius'] * 2 * hs
    white = hex_rgb(GLYPH)
    layers = [(lambda x, y: sd_round_rect(x, y, hs, hs, tile_r), tile_colour)]
    R, W, rr = g['R'], g['W'], g['corner']
    for a0, a1, h0, h1 in segments(g):
        layers.append((lambda x, y, a0=a0, a1=a1, h0=h0, h1=h1:
                       sd_segment(x, y, R, W, a0, a1, h0, h1, rr), lambda x, y: white))
    reach = R + W                                # the needle ends flush with the ring
    if g['style'] == 'large':
        length = reach - g['tip']
        layers.append((lambda x, y: sd_needle(x, y, length, g['pivot'], g['tip']),
                       lambda x, y: white))
    else:
        bh = g['tip']
        corner = min(bh, 0.6 / size)
        layers.append((lambda x, y: sd_round_rect(x - reach / 2, y, reach / 2, bh, corner),
                       lambda x, y: white))
    if g['dot'] > 0:
        layers.append((lambda x, y: sd_circle(x, y, g['dot']), lambda x, y: white))
        if g['hole'] > 0:
            layers.append((lambda x, y: sd_circle(x, y, g['dot'] * g['hole']), tile_colour))
    return layers


def render(size):
    """RGBA bytes (straight alpha, top row first), anti-aliased from the distances."""
    g = geometry(size)
    layers = shapes(g, size)
    out = bytearray(size * size * 4)
    for j in range(size):
        y = 0.5 - (j + 0.5) / size
        for i in range(size):
            x = (i + 0.5) / size - 0.5
            r = gr = b = a = 0.0                 # premultiplied, sRGB space
            for sdf, colour in layers:
                cov = clamp(0.5 - sdf(x, y) * size, 0.0, 1.0)
                if cov <= 0.0:
                    continue
                cr, cg, cb = colour(x, y)
                r = cr * cov + r * (1 - cov)
                gr = cg * cov + gr * (1 - cov)
                b = cb * cov + b * (1 - cov)
                a = cov + a * (1 - cov)
            k = (j * size + i) * 4
            if a > 0.0:
                out[k] = round(clamp(r / a, 0, 1) * 255)
                out[k + 1] = round(clamp(gr / a, 0, 1) * 255)
                out[k + 2] = round(clamp(b / a, 0, 1) * 255)
                out[k + 3] = round(a * 255)
    return out


# ------------------------------------------------------------------ file formats
def png_bytes(size, rgba):
    raw = bytearray()
    for y in range(size):
        raw.append(0)
        raw += rgba[y * size * 4:(y + 1) * size * 4]

    def chunk(tag, data):
        body = tag + data
        return struct.pack('>I', len(data)) + body + struct.pack('>I', zlib.crc32(body))

    return (b'\x89PNG\r\n\x1a\n'
            + chunk(b'IHDR', struct.pack('>IIBBBBB', size, size, 8, 6, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(bytes(raw), 9))
            + chunk(b'IEND', b''))


def dib_bytes(size, rgba):
    """Classic 32-bit icon image: BITMAPINFOHEADER, BGRA rows bottom-up, AND mask."""
    header = struct.pack('<IiiHHIIiiII', 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    pixels = bytearray()
    for y in range(size - 1, -1, -1):
        for x in range(size):
            k = (y * size + x) * 4
            pixels += bytes((rgba[k + 2], rgba[k + 1], rgba[k], rgba[k + 3]))
    stride = ((size + 31) // 32) * 4
    mask = bytearray()
    for y in range(size - 1, -1, -1):
        row = bytearray(stride)
        for x in range(size):
            if rgba[(y * size + x) * 4 + 3] == 0:
                row[x // 8] |= 0x80 >> (x % 8)
        mask += row
    return header + bytes(pixels) + bytes(mask)


def ico_bytes(images):
    """images: list of (size, rgba). PNG for 256 px, classic DIB below (what Windows expects)."""
    entries, blobs = [], []
    offset = 6 + 16 * len(images)
    for size, rgba in images:
        blob = png_bytes(size, rgba) if size >= 256 else dib_bytes(size, rgba)
        dim = 0 if size >= 256 else size
        entries.append(struct.pack('<BBBBHHII', dim, dim, 0, 0, 1, 32, len(blob), offset))
        blobs.append(blob)
        offset += len(blob)
    return struct.pack('<HHH', 0, 1, len(images)) + b''.join(entries) + b''.join(blobs)


def svg_text():
    g = geometry(256)
    S = 256.0

    def pt(radius, angle):
        return (S / 2 + S * radius * math.cos(angle), S / 2 - S * radius * math.sin(angle))

    def f(v):
        return ('%.2f' % v).rstrip('0').rstrip('.')

    m = g['margin'] * S
    side = S - 2 * m
    rr = g['corner']
    R, W = g['R'], g['W']
    paths = []
    # Each ring piece is drawn shrunk by `corner` and then stroked with a round join
    # of the same width, which rounds its corners exactly like the raster version.
    ro, ri = R + W - rr, R - W + rr
    for a0, a1, h0, h1 in segments(g):
        s_o, e_o = a0 + math.asin((h0 + rr) / ro), a1 - math.asin((h1 + rr) / ro)
        s_i, e_i = a0 + math.asin((h0 + rr) / ri), a1 - math.asin((h1 + rr) / ri)
        large_o = 1 if e_o - s_o > math.pi else 0
        large_i = 1 if e_i - s_i > math.pi else 0
        p0, p1, p2, p3 = pt(ro, s_o), pt(ro, e_o), pt(ri, e_i), pt(ri, s_i)
        paths.append('M%s %s A%s %s 0 %d 0 %s %s L%s %s A%s %s 0 %d 1 %s %s Z' % (
            f(p0[0]), f(p0[1]), f(ro * S), f(ro * S), large_o, f(p1[0]), f(p1[1]),
            f(p2[0]), f(p2[1]), f(ri * S), f(ri * S), large_i, f(p3[0]), f(p3[1])))
    ring = ' '.join(paths)

    length = R + W - g['tip']
    r0, r1 = g['pivot'], g['tip']
    b = (r0 - r1) / length
    a = math.sqrt(1 - b * b)
    c = S / 2

    def xy(x, y):
        return '%s %s' % (f(c + S * x), f(c - S * y))

    needle = 'M%s L%s A%s %s 0 0 1 %s L%s A%s %s 0 1 1 %s Z' % (
        xy(r0 * b, r0 * a), xy(length + r1 * b, r1 * a), f(r1 * S), f(r1 * S),
        xy(length + r1 * b, -r1 * a), xy(r0 * b, -r0 * a), f(r0 * S), f(r0 * S),
        xy(r0 * b, r0 * a))

    return '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">
  <title>GearLite</title>
  <defs>
    <linearGradient id="tile" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="102.4" y2="307.2">
      <stop offset="0" stop-color="{top}"/>
      <stop offset="1" stop-color="{bottom}"/>
    </linearGradient>
  </defs>
  <rect x="{m}" y="{m}" width="{side}" height="{side}" rx="{rx}" fill="url(#tile)"/>
  <g fill="{glyph}">
    <path d="{ring}" stroke="{glyph}" stroke-width="{sw}" stroke-linejoin="round"/>
    <path d="{needle}"/>
    <circle cx="128" cy="128" r="{dot}"/>
  </g>
  <circle cx="128" cy="128" r="{hole}" fill="url(#tile)"/>
</svg>
'''.format(top=TILE_TOP, bottom=TILE_BOTTOM, glyph=GLYPH, m=f(m), side=f(side),
           rx=f(g['tile_radius'] * side), ring=ring, sw=f(2 * rr * S), needle=needle,
           dot=f(g['dot'] * S), hole=f(g['dot'] * g['hole'] * S))


def main():
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]   # the sizes Windows asks for
    images = {s: render(s) for s in sizes}

    def write(rel, data, mode='wb'):
        path = os.path.join(ROOT, rel)
        with open(path, mode, **({'encoding': 'utf-8', 'newline': '\n'} if 'b' not in mode else {})) as fh:
            fh.write(data)
        print('wrote', rel, '(%d bytes)' % os.path.getsize(path))

    write(os.path.join('assets', 'gearlite.ico'), ico_bytes([(s, images[s]) for s in sizes]))
    write(os.path.join('assets', 'icon32.rgba'), bytes(images[32]))
    write(os.path.join('assets', 'icon64.rgba'), bytes(images[64]))
    write(os.path.join('docs', 'images', 'logo.png'), png_bytes(256, images[256]))
    write(os.path.join('assets', 'logo.svg'), svg_text(), 'w')


if __name__ == '__main__':
    main()
