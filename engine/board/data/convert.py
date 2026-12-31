#!/usr/bin/env python3
"""Makes engine/board's embedded Earth from public sources, once.

  uv run --with numpy --with pillow python -I engine/board/data/convert.py SOURCES OUT

SOURCES is a folder that keeps what is downloaded (made if missing); OUT gets
two files, which are committed and embedded in the crate:

earth.bin      deflated (zlib). Natural Earth 1:50m (public domain): land, lakes,
               rivers and countries. Every number is a LEB128 varint, signed ones
               zigzag; text is its length and UTF-8 bytes. A path is its number of
               points, then longitude and latitude steps in 1/200 degree, from 0, 0.
               "BRD1", then: land rings; lake rings; rivers (name, rank, path);
               countries (name, ISO code, number of rings, rings).
elevation.png  8-bit grey, 4096 x 2048, equirectangular, north first. Terrarium
               tiles at zoom 4 (Mapzen, AWS Terrain Tiles). From code c, metres:
               c >= 96: ((c - 96) / 1.69)^2, else: -((95 - c) / 0.9)^2.
"""
import io
import json
import sys
import urllib.request
import zlib
from pathlib import Path

import numpy as np
from PIL import Image

NE = "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/"
TILES = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/4/{x}/{y}.png"
STEP = 200  # a degree
W, H = 4096, 2048


def fetched(url, path):
    if not path.exists():
        with urllib.request.urlopen(url, timeout=60) as r:
            path.write_bytes(r.read())
    return path.read_bytes()


def uint(out, n):
    while n >= 0x80:
        out.append(n & 0x7F | 0x80)
        n >>= 7
    out.append(n)


def text(out, s):
    b = s.encode()
    uint(out, len(b))
    out += b


def snapped(points):
    was, kept = None, []
    for lon, lat, *_ in points:
        p = (round(lon * STEP), round(lat * STEP))
        if p != was:
            kept.append(p)
        was = p
    return kept


def path(out, points):
    uint(out, len(points))
    x = y = 0
    for p in points:
        for d in (p[0] - x, p[1] - y):
            uint(out, d * 2 if d >= 0 else -d * 2 - 1)
        x, y = p


def rings(geometry):
    c = geometry["coordinates"]
    polygons = [c] if geometry["type"] == "Polygon" else c
    made = [snapped(r) for p in polygons for r in p]
    # (A ring is closed by its reader: its last point, the first again, goes.)
    made = [r[:-1] if r[0] == r[-1] else r for r in made]
    return [r for r in made if len(r) >= 3]


def lines(geometry):
    c = geometry["coordinates"]
    made = [snapped(r) for r in ([c] if geometry["type"] == "LineString" else c)]
    return [r for r in made if len(r) >= 2]


def all_paths(out, made):
    uint(out, len(made))
    for r in made:
        path(out, r)


def vectors(src):
    def features(name):
        found = json.loads(fetched(NE + name + ".geojson", src / f"{name}.geojson"))["features"]
        return [f for f in found if f["geometry"]]

    out = bytearray(b"BRD1")
    for name in ("ne_50m_land", "ne_50m_lakes"):
        all_paths(out, [r for f in features(name) for r in rings(f["geometry"])])
    rivers = []
    for f in features("ne_50m_rivers_lake_centerlines"):
        p = f["properties"]
        name = p.get("name_en") or p.get("name") or ""
        rivers += [(name, int(p.get("scalerank") or 0), r) for r in lines(f["geometry"])]
    uint(out, len(rivers))
    for name, rank, r in rivers:
        text(out, name)
        uint(out, rank)
        path(out, r)
    countries = features("ne_50m_admin_0_countries")
    uint(out, len(countries))
    for f in countries:
        p = f["properties"]
        text(out, p["NAME_EN"] or p["NAME"])
        text(out, p["ADM0_A3"])
        all_paths(out, rings(f["geometry"]))
    return bytes(out)


def elevation(src):
    merc = np.zeros((4096, 4096), np.float64)
    for y in range(16):
        for x in range(16):
            b = fetched(TILES.format(x=x, y=y), src / f"4_{x}_{y}.png")
            t = np.asarray(Image.open(io.BytesIO(b)).convert("RGB"), np.float64)
            merc[y * 256 : y * 256 + 256, x * 256 : x * 256 + 256] = (
                t[..., 0] * 256 + t[..., 1] + t[..., 2] / 256 - 32768
            )
    lat = np.radians(90 - (np.arange(H) + 0.5) * 180 / H)
    limit = np.radians(85.05)
    lat = np.clip(lat, -limit, limit)
    my = (1 - np.arcsinh(np.tan(lat)) / np.pi) / 2 * 4096 - 0.5
    my = np.clip(my, 0, 4095)
    y0 = np.minimum(np.floor(my).astype(int), 4094)
    k = (my - y0)[:, None]
    return merc[y0] * (1 - k) + merc[y0 + 1] * k


def coded(m):
    up = 96 + np.round(1.69 * np.sqrt(np.maximum(m, 0)))
    down = 95 - np.round(0.9 * np.sqrt(np.maximum(-m, 0)))
    return np.clip(np.where(m >= 0, up, down), 0, 255).astype(np.uint8)


def main():
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    for d in (src / "ne", src / "terrarium", out):
        d.mkdir(parents=True, exist_ok=True)
    raw = vectors(src / "ne")
    (out / "earth.bin").write_bytes(zlib.compress(raw, 9))
    Image.fromarray(coded(elevation(src / "terrarium"))).save(out / "elevation.png", optimize=True)
    for name in ("earth.bin", "elevation.png"):
        print(name, (out / name).stat().st_size)


if __name__ == "__main__":
    main()
