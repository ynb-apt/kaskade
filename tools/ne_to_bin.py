#!/usr/bin/env python3
"""Wandelt Natural-Earth-Shapefiles (Public Domain) in assets/world.bin um.

Quelle (einmalig herunterladen, entpacken):
  https://naciscdn.org/naturalearth/50m/physical/ne_50m_coastline.zip
  https://naciscdn.org/naturalearth/50m/cultural/ne_50m_admin_0_boundary_lines_land.zip

Aufruf:
  python3 -I tools/ne_to_bin.py <ne_50m_coastline.shp> <ne_50m_admin_0_boundary_lines_land.shp> assets/world.bin

Format (little-endian):
  b"KMAP" u8 version=1, u32 anzahl
  je Linie: u8 art (0 = Küste, 1 = Grenze), u32 n, n × (i16 lon·100, i16 lat·100)
"""
import struct
import sys

TOLERANCE = 0.02   # Grad; ~2 km, auch bei maximalem Zoom unsichtbar
MIN_LAT = -61.0    # Antarktis wird von der Karte ohnehin abgeschnitten


def read_polylines(path):
    """Minimaler Shapefile-Leser für PolyLine (Typ 3). Prüft Längen defensiv."""
    data = open(path, "rb").read()
    if len(data) < 100 or struct.unpack(">i", data[0:4])[0] != 9994:
        raise ValueError(f"{path}: kein Shapefile")
    shape_type = struct.unpack("<i", data[32:36])[0]
    if shape_type != 3:
        raise ValueError(f"{path}: Shape-Typ {shape_type}, erwartet 3 (PolyLine)")
    off = 100
    while off + 8 <= len(data):
        _num, length_words = struct.unpack(">ii", data[off:off + 8])
        rec = data[off + 8:off + 8 + length_words * 2]
        off += 8 + length_words * 2
        if len(rec) < 44 or struct.unpack("<i", rec[0:4])[0] != 3:
            continue
        nparts, npoints = struct.unpack("<ii", rec[36:44])
        if nparts < 0 or npoints < 0 or 44 + nparts * 4 + npoints * 16 > len(rec):
            raise ValueError(f"{path}: kaputter Datensatz")
        parts = list(struct.unpack(f"<{nparts}i", rec[44:44 + nparts * 4])) + [npoints]
        pts_off = 44 + nparts * 4
        pts = [struct.unpack("<dd", rec[pts_off + i * 16:pts_off + i * 16 + 16]) for i in range(npoints)]
        for a, b in zip(parts, parts[1:]):
            if 0 <= a < b <= npoints:
                yield pts[a:b]


def simplify(pts, tol):
    """Douglas-Peucker, iterativ."""
    if len(pts) < 3:
        return pts
    keep = [False] * len(pts)
    keep[0] = keep[-1] = True
    stack = [(0, len(pts) - 1)]
    while stack:
        a, b = stack.pop()
        (x1, y1), (x2, y2) = pts[a], pts[b]
        dx, dy = x2 - x1, y2 - y1
        norm = (dx * dx + dy * dy) ** 0.5
        best, idx = -1.0, -1
        for i in range(a + 1, b):
            x, y = pts[i]
            d = abs(dy * x - dx * y + x2 * y1 - y2 * x1) / norm if norm else ((x - x1) ** 2 + (y - y1) ** 2) ** 0.5
            if d > best:
                best, idx = d, i
        if best > tol:
            keep[idx] = True
            stack += [(a, idx), (idx, b)]
    return [p for p, k in zip(pts, keep) if k]


def split_south(pts):
    """Teilt Linien an der Antarktis-Grenze."""
    cur = []
    for p in pts:
        if p[1] < MIN_LAT:
            if len(cur) > 1:
                yield cur
            cur = []
        else:
            cur.append(p)
    if len(cur) > 1:
        yield cur


def main():
    coast, borders, out = sys.argv[1:4]
    lines = []
    for kind, path in ((1, borders), (0, coast)):
        for line in read_polylines(path):
            for part in split_south(line):
                s = simplify(part, TOLERANCE)
                q = []
                for x, y in s:
                    p = (round(x * 100), round(y * 100))
                    if not q or q[-1] != p:
                        q.append(p)
                if len(q) > 1:
                    lines.append((kind, q))
    buf = bytearray(b"KMAP") + struct.pack("<BI", 1, len(lines))
    for kind, q in lines:
        buf += struct.pack("<BI", kind, len(q))
        for x, y in q:
            buf += struct.pack("<hh", x, y)
    open(out, "wb").write(buf)
    n = sum(len(q) for _, q in lines)
    print(f"{out}: {len(lines)} Linien, {n} Punkte, {len(buf) // 1024} KB")


if __name__ == "__main__":
    main()
