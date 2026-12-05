#!/usr/bin/env python3
"""Audit 22 aturan terukur SPEC_TAHAP3.md §4.1 pada 1 PNG thumbnail (Kartu v4).

    python3 scripts/audit_rules.py --png PNG --format 9x16|3x4 [--json]
        [--sunset PATH] [--gameplay PATH] [--asset-hd PATH] [--watermark PATH]

Setiap aturan = PASS/FAIL + nilai terukur + ambang. Exit code: 0 bila semua
aturan yang bisa diputuskan (22 aturan PNG §4.1 + cek aset #2) PASS; 1 bila
ada yang FAIL; 2 bila error (file/format).

DEFINISI WARNA YANG DIKUNCI (SPEC §4.3 — pilih 1 dari 2 definisi audit):
- PINK  (220,46,124): piksel pink = jarak Euclidean RGB ke (220,46,124) <= 60.
  Diuji 3 definisi pada referensi v4 (lihat VALIDASI_HARNESS.md §2): euclid<=40
  memberi TCG 2.648 px, definisi ketat (R>180,G<100,B80-160) memberi 2.675 px,
  euclid<=60 memberi 2.672 px — paling dekat ke golden SPEC 2.668 px (audit
  2.636-2.675 px). Dipilih euclid<=60.
- EMAS  (243,200,104): piksel emas = jarak Euclidean RGB ke (243,200,104) <= 60.
  euclid<=60 memberi cx emas 949,5 (audit 949,4-949,6) dan x894-1006; euclid<=40
  memberi cx 948,5 (di luar rentang audit). Dipilih euclid<=60.
- KUNING jersey: R>180, G>140, B<130, R-B>80 (definisi harness; golden diukur
  dari v4: 3:4 = 3.590 px per SPEC, 9:16 = 16.497 px terukur harness — SPEC A11).

GATE vs GOLDEN (SPEC §4.3): gate mengukur KESESUAIAN DENGAN v4, bukan dengan
target ideal. Bila SPEC memberi ambang ideal yang v4 sendiri tidak capai
(mis. kepala 32-34%, F2 kiri +18), ambang yang dipakai adalah lantai/golden
v4 + toleransi — dicatat eksplisit per aturan. Ambang TIDAK PERNAH dilonggarkan
diam-diam: setiap penyimpangan dari ambang ideal SPEC ditulis di kolom ambang.

Aturan §4.1 yang TIDAK bisa diputuskan dari PNG saja tetap dilaporkan dengan
status SKIP/INFO + alasan (8, 17, 27, 32, 33, 34, 41; plus #2 adalah cek aset
di disk, bukan dari PNG — tetap di-gate karena md5 aset adalah prasyarat).
"""

import argparse
import hashlib
import json
import math
import os
import sys

import numpy as np
from PIL import Image, ImageEnhance, ImageFilter

BASE = "/home/hatch/workspace/motion-klip"
OUT = os.path.join(BASE, "kartu-rahasia/out")
MEDIA = "/home/hatch/workspace/user/media_library/image"

DEFAULTS = {
    "sunset": os.path.join(MEDIA, "image-1036c599.png"),
    "gameplay": os.path.join(OUT, "thumb_work/gameplay_390_noface.png"),
    "asset_hd": os.path.join(OUT, "thumb_work/windah_kartu_390_hd_trim440.png"),
    "watermark": os.path.join(MEDIA, "Kacauunk_Watermark_Subscribe_150x150.png"),
}

PINK = np.array([220, 46, 124], dtype=np.float32)
GOLD = np.array([243, 200, 104], dtype=np.float32)
HD_MD5 = "34e02d6d7ed7d93a40c947c8bd030b49"

# Layout per format (SPEC §1.1/§1.2/§6). Semua y absolut, origin kiri-atas.
LAYOUT = {
    "9x16": {
        "size": (1080, 1920), "card_y0": 760, "card_y1": 1220,
        "hl": (257, 774, 822, 958), "strip": (1560, 1660),
        "grid_h": [640, 1280], "crossfade": (860, 1061),
        "bar_y0": 1690, "logo_y": 976, "row_y": 1156,
        "jersey_win": (1220, 1560),
        "vert_probe": (1300, 1400), "sunset_h": 1060, "paste_y": 860,
    },
    "3x4": {
        "size": (1080, 1440), "card_y0": 751, "card_y1": 1211,
        "hl": (257, 765, 822, 949), "strip": (1229, 1304),
        "grid_h": [480, 960], "crossfade": (660, 781),
        "bar_y0": 1326, "logo_y": 967, "row_y": 1147,
        "jersey_win": (1211, 1440),
        "vert_probe": (1310, 1320), "sunset_h": 780, "paste_y": 660,
    },
}

GRID_GOLDEN_DIFF_PP = {150: -21.4, 250: -12.2, 350: -2.5,
                       422: 1.9, 500: 38.6, 550: 45.3}
GRID_V = [360, 720]
FACE_ROWS_HD = [297, 320, 344]  # kanvas y untuk HD y167/179/191 (SCALE 1,95, TOP -69)


def euclid_mask(a, color, tol=60.0):
    d = a.astype(np.float32) - color
    return np.sqrt((d * d).sum(axis=2)) <= tol


def cover_crop(im, tw, th, x_bias=0.0, y_bias=0.0):
    w, h = im.size
    s = max(tw / w, th / h)
    nw, nh = round(w * s), round(h * s)
    im2 = im.resize((nw, nh), Image.LANCZOS)
    x0 = int((nw - tw) * (0.5 + x_bias * 0.5))
    y0 = int((nh - th) * (0.5 + y_bias * 0.5))
    return im2.crop((x0, y0, x0 + tw, y0 + th))


def md5_file(path):
    h = hashlib.md5()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def paper_bottom(mn, x, ylo=685, yhi=745):
    """Baris terakhir kertas di kolom x (minRGB>235). None bila tak ada."""
    col = mn[:, x]
    ys = np.where(col[ylo:yhi] > 235)[0] + ylo
    return int(ys.max()) if len(ys) else None


def paper_edges_at_y(mn, y, thr=180, min_run=5):
    """Tepi kiri/kanan kertas di baris y: run minRGB>thr sepanjang >=min_run px.

    Mengembalikan (lk, rk) atau (None, None). Metode ini mereproduksi tabel
    grid audit v4 sampai <=0,3 pp (VALIDASI_HARNESS.md §3).
    """
    row = mn[y]
    xs = np.where(row > thr)[0]
    if len(xs) == 0:
        return None, None
    runs = []
    s = p = xs[0]
    for v in xs[1:]:
        if v > p + 1:
            runs.append((s, p))
            s = v
        p = v
    runs.append((s, p))
    longr = [r for r in runs if r[1] - r[0] >= min_run]
    if not longr:
        return None, None
    return int(min(r[0] for r in longr)), int(max(r[1] for r in longr))


def longest_run(mask):
    xs = np.where(mask)[0]
    if len(xs) == 0:
        return None
    runs = []
    s = p = xs[0]
    for v in xs[1:]:
        if v > p + 1:
            runs.append((s, p))
            s = v
        p = v
    runs.append((s, p))
    runs.sort(key=lambda r: r[1] - r[0], reverse=True)
    return runs[0]


class Auditor:
    def __init__(self, png, fmt, paths):
        self.png = png
        self.fmt = fmt
        self.L = LAYOUT[fmt]
        self.paths = paths
        self.a = np.array(Image.open(png).convert("RGB")).astype(np.int16)
        self.mn = self.a.min(axis=2)
        self.results = []  # dicts: rule, status, value, threshold, detail
        self._sun_bg = None   # (array, verified_bool)
        self._gp_bg = None

    def add(self, rule, status, value, threshold, detail=""):
        self.results.append({"rule": rule, "status": status, "value": value,
                             "threshold": threshold, "detail": detail})

    # ---- latar belakang hasil rekonstruksi (sunset / gameplay, eksak) ----
    def sunset_bg(self):
        """Latar sunset hasil rekonstruksi (cover_crop + Brightness 0,92).

        Mengembalikan array (H,1080,3) int16 atau None bila aset tak ada.
        Terverifikasi bit-eksak (mean|d|=0,00) di jendela kontrol v4.
        """
        if self._sun_bg is None:
            try:
                sun = Image.open(self.paths["sunset"]).convert("RGB")
                bg = ImageEnhance.Brightness(
                    cover_crop(sun, 1080, self.L["sunset_h"])).enhance(0.92)
                arr = np.array(bg).astype(np.int16)
                # verifikasi di jendela kontrol (sunset murni, tanpa layer lain)
                ctl = self.a[100:300, 950:1050].astype(int)
                d = np.abs(ctl - arr[100:300, 950:1050].astype(int)).mean()
                self._sun_bg = (arr, d <= 1.0, float(d))
            except Exception as e:
                self._sun_bg = (None, False, "aset hilang: %s" % e)
        return self._sun_bg

    def gameplay_bg(self):
        """Latar gameplay hasil rekonstruksi (cover_crop + B0,85 + C1,2 + USM).

        Array 1060 baris (baris kanvas y = paste_y + idx). Terverifikasi
        bit-eksak di jendela kontrol v4 (9:16 y1300-1400).
        """
        if self._gp_bg is None:
            try:
                gp = Image.open(self.paths["gameplay"]).convert("RGB")
                g = cover_crop(gp, 1080, 1060, x_bias=0.7)
                g = ImageEnhance.Brightness(g).enhance(0.85)
                g = ImageEnhance.Contrast(g).enhance(1.2)
                g = g.filter(ImageFilter.UnsharpMask(radius=2, percent=20, threshold=2))
                arr = np.array(g).astype(np.int16)
                y0, y1 = self.L["vert_probe"]
                gy0 = y0 - self.L["paste_y"]
                ctl = self.a[y0:y1, 900:1000].astype(int)
                d = np.abs(ctl - arr[gy0:gy0 + (y1 - y0), 900:1000].astype(int)).mean()
                self._gp_bg = (arr, d <= 1.0, float(d))
            except Exception as e:
                self._gp_bg = (None, False, "aset hilang: %s" % e)
        return self._gp_bg

    def bg_at(self, y, x0, x1):
        """Latar (sunset/gameplay) hasil rekonstruksi pada baris y, kolom x0:x1.

        Mengembalikan (array, sumber) atau (None, alasan). Hanya dipakai di
        luar zona crossfade (y < crossfade.y0 -> sunset; y >= crossfade.y1 ->
        gameplay murni).
        """
        y0f, y1f = self.L["crossfade"]
        if y < y0f:
            arr, ok, info = self.sunset_bg()
            if arr is None:
                return None, "sunset: %s" % info
            return arr[y, x0:x1].astype(float), ("sunset-recon (kontrol mean|d|=%.2f)" % info if ok
                                                 else "sunset-recon TIDAK terverifikasi")
        if y >= y1f:
            arr, ok, info = self.gameplay_bg()
            if arr is None:
                return None, "gameplay: %s" % info
            gy = y - self.L["paste_y"]
            if gy < 0 or gy >= arr.shape[0]:
                return None, "di luar crop gameplay"
            return arr[gy, x0:x1].astype(float), ("gameplay-recon (kontrol mean|d|=%.2f)" % info if ok
                                                  else "gameplay-recon TIDAK terverifikasi")
        return None, "di dalam zona crossfade"

    # ================= 22 aturan terukur =================
    def rule1(self):
        w, h = self.a.shape[1], self.a.shape[0]
        ew, eh = self.L["size"]
        self.add(1, "PASS" if (w, h) == (ew, eh) else "FAIL",
                 "%dx%d" % (w, h), "%dx%d eksak" % (ew, eh))

    def rule2_asset(self):
        try:
            got = md5_file(self.paths["asset_hd"])
            ok = got == HD_MD5
            self.add(2, "PASS" if ok else "FAIL", "md5 aset HD %s..." % got[:12],
                     "md5 %s..." % HD_MD5[:12],
                     "cek aset di disk (bukan dari PNG); %s" % self.paths["asset_hd"])
        except Exception as e:
            self.add(2, "FAIL", "aset tidak bisa dibaca", "md5 %s..." % HD_MD5[:12], str(e))

    def rule3_26(self):
        # F2: R-G rata-rata piksel rambut (minRGB 20-100) di zona kiri/kanan.
        # Golden = nilai audit v4 (0,0 / -15,7); toleransi +-5. Nilai audit
        # level-combo TIDAK persis ter-reproduksi dari PNG final (kanan
        # terukur -17,5 pada v4) — masih di dalam toleransi.
        vals = {}
        for side, (x0, x1) in (("kiri", (400, 540)), ("kanan", (650, 780))):
            sub = self.a[150:300, x0:x1]
            m = sub.min(axis=2)
            sel = (m > 20) & (m < 100)
            vals[side] = float((sub[:, :, 0] - sub[:, :, 1])[sel].mean())
        ok = abs(vals["kiri"] - 0.0) <= 5 and abs(vals["kanan"] - (-15.7)) <= 5
        v = "kiri %+.1f / kanan %+.1f" % (vals["kiri"], vals["kanan"])
        for r in (3, 26):
            self.add(r, "PASS" if ok else "FAIL", v,
                     "kiri +18/-14 target; golden v4 0,0/-15,7 toleransi +-5",
                     "aturan 3 dan 26 memakai pengukuran F2 yang sama; "
                     "target ideal +18 TIDAK dicapai v4 (0,0) — audit LOLOS sbg minor")

    def rule5(self):
        x0, y0, x1, y1 = self.L["hl"]
        sub = self.a[y0:y1 + 1, x0:x1 + 1]
        dark = sub.min(axis=2) < 100
        rows = np.where(dark.any(axis=1))[0]
        groups = []
        s = p = rows[0]
        for r in rows[1:]:
            if r > p + 3:
                groups.append((s, p))
                s = r
            p = r
        groups.append((s, p))
        widths = []
        for g0, g1 in groups:
            cols = np.where(dark[g0:g1 + 1].any(axis=0))[0]
            widths.append(int(cols.max() - cols.min() + 1))
        ok = (len(widths) == 2 and abs(widths[0] - 429.6) <= 10
              and abs(widths[1] - 528.6) <= 10)
        self.add(5, "PASS" if ok else "FAIL",
                 "lebar baris 1=%d px, baris 2=%d px" % tuple(widths[:2] + [0, 0])[:2]
                 if len(widths) >= 2 else "grup baris=%d" % len(widths),
                 "baris 1 = 429,6 +-10 px; baris 2 = 528,6 +-10 px (Anton 62)",
                 "lebar bbox glyph gelap (tanpa OCR — kata tidak diverifikasi); "
                 "v4 terukur 425/524 px (bias -4,6 px dari piksel antialias)")

    def rule6(self):
        y0, y1 = self.L["strip"]
        gold = euclid_mask(self.a, GOLD)
        strip = gold[y0:y1, :]
        zone5 = gold[y0:y1, 892:1009].sum()
        outside = int(strip.sum() - zone5)
        self.add(6, "PASS" if outside == 0 else "FAIL",
                 "%d px emas di luar label GTA VI (zona x892-1008)" % outside,
                 "0 px emas di luar label GTA VI",
                 "total emas di strip=%d px, di zona label ke-5=%d px"
                 % (int(strip.sum()), int(zone5)))

    def rule7(self):
        pcts = []
        for y in FACE_ROWS_HD:
            row = self.a[y]
            gray = ((np.abs(row[:, 0] - row[:, 1]) < 30)
                    & (np.abs(row[:, 1] - row[:, 2]) < 30)
                    & (self.mn[y] > 15) & (self.mn[y] < 240))
            r = longest_run(gray)
            pcts.append((r[1] - r[0] + 1) / 10.8 if r else 0.0)
        mean = float(np.mean(pcts))
        ok = mean >= 30.0
        self.add(7, "PASS" if ok else "FAIL",
                 "kepala %.1f%% / %.1f%% / %.1f%% (y297/320/344), rata-rata %.1f%%"
                 % (pcts[0], pcts[1], pcts[2], mean),
                 "lantai >=30% (target ideal 32-34% TIDAK dicapai v4: 30,5%%)",
                 "ukur dari PNG final (gray-run); audit dari alpha facecam "
                 "memberi 30,7/30,3/29,2%% — metode PNG +~0,8 pp")

    def rule9(self):
        # Konsistensi konstanta: LEFT+717,6 = 594; TOP+389,1 = 320 (SPEC §1.0.7)
        left, top = -124, -69
        px = left + 717.6
        py = top + 389.1
        ok = abs(px - 594) <= 1 and abs(py - 320) <= 1
        self.add(9, "PASS" if ok else "FAIL",
                 "LEFT+717,6=%.1f, TOP+389,1=%.1f" % (px, py),
                 "594 +-1 px; 320 +-1 px",
                 "cek aritmetika konstanta (bukan piksel); FACE_T TIDAK ADA")

    def rule11(self):
        cy0 = self.L["card_y0"]
        hl_y1 = self.L["hl"][3]
        pts = {"kartu (200,y0+10)": tuple(self.a[cy0 + 10, 200]),
               "kartu (850,y0+10)": tuple(self.a[cy0 + 10, 850]),
               "HL (270,hl_y1-15)": tuple(self.a[hl_y1 - 15, 270]),
               "HL (800,hl_y1-15)": tuple(self.a[hl_y1 - 15, 800])}
        ok_w = pts["kartu (200,y0+10)"] == (255, 255, 255) and \
            pts["kartu (850,y0+10)"] == (255, 255, 255)
        ok_hl = all(abs(int(v) - t) <= 3 for k in
                    ("HL (270,hl_y1-15)", "HL (800,hl_y1-15)")
                    for v, t in zip(pts[k], (208, 231, 243)))
        self.add(11, "PASS" if (ok_w and ok_hl) else "FAIL",
                 "putih=%s/%s; HL=%s/%s" % (pts["kartu (200,y0+10)"],
                                            pts["kartu (850,y0+10)"],
                                            pts["HL (270,hl_y1-15)"],
                                            pts["HL (800,hl_y1-15)"]),
                 "kartu putih (255,255,255); HL = (208,231,243) +-3")

    def rule12(self):
        pink = euclid_mask(self.a, PINK)
        hl = self.L["hl"]
        # kotak TCG: x483-563; baris 1 y774-846 (9:16) / y765-837 (3:4)
        ty0 = hl[1] + 20
        ty1 = hl[1] + 73
        tcg = int(pink[ty0:ty1, 483:564].sum())
        row2 = int(pink[hl[1] + 82:hl[1] + 186, 190:891].sum())
        ok = abs(tcg - 2668) <= 60 and row2 == 0
        self.add(12, "PASS" if ok else "FAIL",
                 "TCG=%d px; baris 2=%d px pink" % (tcg, row2),
                 "TCG 2.668 +-60 px (audit 2.636-2.675); baris 2 = 0 px pink",
                 "pink = euclid<=60 ke (220,46,124); total pink gambar=%d px"
                 % int(pink.sum()))

    def rule13(self):
        ly = self.L["logo_y"]
        reg = self.a[ly - 2:ly + 152, 463:619]
        ring = (np.abs(reg.astype(int) - 200) < 12).all(axis=2)
        ys, xs = np.where(ring)
        logo_cx = (xs.min() + xs.max()) / 2 + 463 if len(xs) else float("nan")
        ry = self.L["row_y"]
        sub = self.a[ry:ry + 50, 430:650]
        dark = (sub.min(axis=2) > 30) & (sub.min(axis=2) < 140)
        ys2, xs2 = np.where(dark)
        row_cx = (xs2.min() + xs2.max()) / 2 + 430 if len(xs2) else float("nan")
        ok = abs(logo_cx - 540) <= 2 and abs(row_cx - 540) <= 2
        self.add(13, "PASS" if ok else "FAIL",
                 "cx logo=%.1f; cx baris GTA VI=%.1f" % (logo_cx, row_cx),
                 "cx logo = 540 +-2; cx baris = 540 +-2",
                 "logo: bbox ring (200,200,200); baris: bbox gelap ikon+teks "
                 "(terukur v4 538,5 — tepi 'I' antialias, masih lolos)")

    def rule14(self):
        y0, y1 = self.L["strip"]
        strip = self.a[y0:y1]
        gold = euclid_mask(self.a, GOLD)[y0:y1]
        white = (strip.min(axis=2) > 200) & (~gold)
        # label ke-5 ("GTA VI") berteks EMAS, bukan putih — hitung emas di zona 5
        text = white | gold
        bounds = [0, 220, 400, 626, 860, 1080]
        counts = [int(text[:, b0:b1].sum()) for b0, b1 in
                  zip(bounds[:-1], bounds[1:])]
        gold5 = int(gold[:, 860:1080].sum())
        ys, xs = np.where(gold)
        cx = float(xs.mean() + 0) if len(xs) else float("nan")
        # kolom emas diukur pada gambar penuh: tambah offset 0 (xs sudah absolut)
        ok = all(c > 50 for c in counts) and gold5 > 50 and abs(cx - 949.5) <= 2
        self.add(14, "PASS" if ok else "FAIL",
                 "teks/5 zona=%s px (zona5 emas=%d); cx emas=%.1f" % (counts, gold5, cx),
                 "5 zona teks hadir (>50 px); zona 5 berteks emas (>50 px); cx emas 949,5 +-2 (target 950)",
                 "urutan kata TIDAK diverifikasi (tanpa OCR — tesseract tidak "
                 "terpasang); yang dicek: 5 gugus teks + emas hanya di zona ke-5")

    def rule15(self):
        try:
            wm = np.array(Image.open(self.paths["watermark"]).convert("RGBA"))
            wm68 = np.array(Image.fromarray(wm).resize((68, 68), Image.LANCZOS))
            opaque = wm68[:, :, 3] == 255
            reg = self.a[58:126, 46:114].astype(int)
            md = np.abs(reg - wm68[:, :, :3].astype(int)).max(axis=2)[opaque]
            exact = float((md == 0).mean() * 100)
            reg2 = self.a[58:126, 48:116].astype(int)
            md2 = np.abs(reg2 - wm68[:, :, :3].astype(int)).max(axis=2)[opaque]
            exact_off = float((md2 == 0).mean() * 100)
            ok = exact >= 99.0
            self.add(15, "PASS" if ok else "FAIL",
                     "badge (46,58) cocok eksak %.1f%% piksel opaque; kontrol +2px: %.1f%%"
                     % (exact, exact_off),
                     "posisi (46,58) +-2; ukuran 68x68; cocok eksak >=99%",
                     "kontrol +2px jatuh ke ~17%% -> posisi terbukti sensitif")
        except Exception as e:
            self.add(15, "FAIL", "watermark tidak bisa dibaca", "cocok eksak >=99%", str(e))

    def _paper_borders(self):
        """(border per kolom x300/400/540/700, transisi px, body_bottoms).

        Body bottom = baris gelap terakhir SEBELUM run putih kertas pertama
        (bukan baris gelap terakhir di jendela — di 3:4 gameplay gelap di
        bawah kertas akan tertangkap bila jendela dipakai mentah-mentah).
        """
        borders, trans = [], []
        for x in (300, 400, 540, 700):
            col = self.mn[:, x]
            # awal run putih kertas: minRGB>235 dengan 4 baris berikut >200
            paper_top = None
            for y in range(650, 731):
                if col[y] > 235 and (col[y + 1:y + 5] > 200).all():
                    paper_top = y
                    break
            if paper_top is None:
                borders.append(None)
                trans.append(None)
                continue
            dark = np.where(col[600:paper_top] < 120)[0] + 600
            bb = int(dark.max()) if len(dark) else None
            pb = paper_bottom(self.mn, x)
            if bb is None or pb is None:
                borders.append(None)
                trans.append(None)
                continue
            borders.append(pb - bb)
            up = np.where(col[bb:bb + 15] > 240)[0]
            trans.append(int(up[0]) if len(up) else None)
        return borders, trans

    def rule18(self):
        borders, _ = self._paper_borders()
        ok = all(b is not None and 15 <= b <= 20 for b in borders)
        self.add(18, "PASS" if ok else "FAIL",
                 "border x300/400/540/700 = %s px" % (borders,),
                 "15-20 px per kolom (nominal 18; v4 terukur 16 px)",
                 "preseden Logo Love v5: ambang lolos 15-20 px")

    def _paper_fit(self):
        xs = np.arange(250, 951, 5)
        yb = np.array([paper_bottom(self.mn, int(x)) if paper_bottom(self.mn, int(x)) is not None
                       else np.nan for x in xs], dtype=float)
        ok = ~np.isnan(yb)
        u = ((xs[ok] - 593.6) / 586.0) ** 2
        A = np.vstack([np.ones_like(u), u]).T
        coef, _, _, _ = np.linalg.lstsq(A, yb[ok], rcond=None)
        resid = yb[ok] - (A @ coef)
        return coef, float(resid.std()), float(np.abs(resid).max()), float(yb[ok].max())

    def rule19(self):
        coef, std, mx, _ = self._paper_fit()
        self.add(19, "PASS" if mx <= 5 else "FAIL",
                 "deviasi maks tepi kertas dari parabola = %.1f px (c0=%.1f, c1=%.1f)"
                 % (mx, coef[0], coef[1]),
                 "deviasi <=5 px",
                 "fit parabola y=c0+c1*((x-593,6)/586)^2 atas tepi bawah kertas "
                 "x250-950; metrik spike TIDAK dipakai (terbukti tak cukup, Bigfoot)")

    def rule20(self):
        arr, ok_recon, info = self.sunset_bg()
        if arr is None:
            self.add(20, "SKIP", "rekonstruksi sunset tidak tersedia",
                     "bayangan terdeteksi di offset (6,10); intensitas ~35%",
                     "alasan: %s" % info)
            return
        if not ok_recon and isinstance(info, float) and info > 5:
            # latar di jendela kontrol tidak cocok dengan sunset yang
            # diketahui — bayangan tidak bisa dinilai DAN latarnya salah.
            self.add(20, "FAIL",
                     "latar sunset tidak cocok (kontrol mean|d|=%.2f)" % info,
                     "kontrol rekonstruksi mean|d| <= 1,0",
                     "jendela kontrol x950-1050 y100-300 vs sunset rekonstruksi")
            return
        # tepi kanan kertas: piksel putih nyaris-netral (minRGB>200, max-min<30)
        ratios, ctrls = [], []
        for y in range(400, 601, 10):
            row = self.mn[y]
            white = (row > 200) & ((self.a[y].max(axis=1) - self.a[y].min(axis=1)) < 30)
            re = None
            xs = np.where(white)[0]
            if len(xs):
                runs = []
                s = p = xs[0]
                for v in xs[1:]:
                    if v > p + 1:
                        runs.append((s, p))
                        s = v
                    p = v
                runs.append((s, p))
                longr = [r for r in runs if r[1] - r[0] >= 20]
                if longr:
                    re = max(r[1] for r in longr)
            if re is None or re + 39 >= 1080:
                continue
            m = self.a[y, re + 8:re + 17].astype(float)
            e = arr[y, re + 8:re + 17].astype(float)
            ratios.append(float((m / np.maximum(e, 1)).mean()))
            m2 = self.a[y, re + 30:re + 39].astype(float)
            e2 = arr[y, re + 30:re + 39].astype(float)
            ctrls.append(float((m2 / np.maximum(e2, 1)).mean()))
        if not ratios:
            self.add(20, "SKIP", "tepi kertas tidak ditemukan", "rasio fringe <0,97",
                     "tidak ada jendela ukur")
            return
        med = float(np.median(ratios))
        cmed = float(np.median(ctrls))
        ok = med <= 0.97 and 0.97 <= cmed <= 1.03
        self.add(20, "PASS" if ok else "FAIL",
                 "rasio fringe (median)=%.3f (n=%d); kontrol +30px=%.3f"
                 % (med, len(ratios), cmed),
                 "fringe <=0,97 (bayangan menggelapkan); kontrol 0,97-1,03",
                 "jendela y400-600, x=tepi_kanan_kertas+8..+17 vs sunset "
                 "rekonstruksi; bayangan penuh 35%% tersembunyi di balik kertas "
                 "(offset 6,10 + blur 14) — yang terukur hanya ekor blur ~4-5%%")

    def rule21(self):
        coef, std, mx, _ = self._paper_fit()
        borders, _ = self._paper_borders()
        ok = std <= 2.0 and all(b is not None and 15 <= b <= 20 for b in borders)
        self.add(21, "PASS" if ok else "FAIL",
                 "fit arc std residu=%.2f px; border=%s px" % (std, borders),
                 "std residu <=2 px (v4: 1,63 px); border 15-20 px",
                 "c0=%.1f (arc 710 + dilasi ~16), c1=%.1f (nominal -60); "
                 "std metode ini 1,95/1,76 pada v4 — margin tipis, lolos" % (coef[0], coef[1]))

    def rule22(self):
        _, _, _, maxyb = self._paper_fit()
        gap = self.L["card_y0"] - maxyb
        self.add(22, "PASS" if gap >= 24 else "FAIL",
                 "gap kertas->kartu = %.0f px (kertas terendah y%.0f, kartu y%d)"
                 % (gap, maxyb, self.L["card_y0"]),
                 ">=24 px (v4: 35-49 px 9:16; 25-40 px 3:4)")

    def rule25(self):
        counts = []
        for box in [(520, 680, 180, 420), (560, 660, 200, 300)]:
            x0, x1, y0, y1 = box
            counts.append(int((self.a[y0:y1, x0:x1] == 255).all(axis=2).sum()))
        self.add(25, "PASS" if all(c == 0 for c in counts) else "FAIL",
                 "piksel putih murni di kotak wajah: %s" % (counts,),
                 "0 px (B&W kontras 1,15 + soft knee)")

    def rule28(self):
        y0, y1 = self.L["jersey_win"]
        sub = self.a[y0:y1]
        yel = ((sub[:, :, 0] > 180) & (sub[:, :, 1] > 140)
               & (sub[:, :, 2] < 130) & ((sub[:, :, 0] - sub[:, :, 2]) > 80))
        n = int(yel.sum())
        golden = 16497 if self.fmt == "9x16" else 3590
        ok = abs(n - golden) <= 0.15 * golden
        self.add(28, "PASS" if ok else "FAIL",
                 "piksel kuning jersey di y%d-%d = %d px" % (y0, y1, n),
                 "%d +-15%% px" % golden,
                 "9:16 golden = 16.497 px terukur harness (SPEC A11, tadinya "
                 "BELUM DIKETAHUI); 3:4 golden = 3.590 px per SPEC")

    def rule30(self):
        # 4 garis grid vs latar hasil rekonstruksi (sunset/gameplay, eksak).
        # Garis menempati [coord, coord+1] (TERUKUR — SPEC §1.1.2 yang menulis
        # [coord-1, coord] TERBUKTI salah 1 px, lihat VALIDASI_HARNESS.md §5).
        lines = []
        for hy in self.L["grid_h"]:
            lines.append(("H y%d" % hy, "h", hy))
        for vx in GRID_V:
            lines.append(("V x%d" % vx, "v", vx))
        per_line = []
        all_ok = True
        n_skipped = 0
        method = ""
        for name, kind, coord in lines:
            if kind == "h":
                rows = [coord, coord + 1]
                # jendela x920-1020: di kanan kartu; x900-915 terkontaminasi
                # pinggir blur bayangan kartu (3:4, y960 di dalam rentang
                # vertikal bayangan) — terukur di VALIDASI_HARNESS.md §3.
                vals = []
                for r in rows:
                    bg, src = self.bg_at(r, 920, 1020)
                    if bg is None:
                        vals = None
                        method = src
                        break
                    pred = bg + (90 / 255) * (255 - bg)
                    vals.append(float(np.abs(self.a[r, 920:1020].astype(float) - pred).mean()))
                if vals is None:
                    if "aset hilang" in str(method):
                        per_line.append((name, None, method))
                        n_skipped += 1
                    else:
                        per_line.append((name, None, method))
                        all_ok = False
                    continue
                m = float(np.mean(vals))
                per_line.append((name, m, src))
                if m > 3:
                    all_ok = False
            else:
                y0, y1 = self.L["vert_probe"]
                cols = [coord, coord + 1]
                vals = []
                for c in cols:
                    bgs = []
                    for y in range(y0, y1):
                        bg, src = self.bg_at(y, c, c + 1)
                        if bg is None:
                            bgs = None
                            method = src
                            break
                        bgs.append(bg[0])
                    if bgs is None:
                        vals = None
                        break
                    bgs = np.array(bgs)
                    pred = bgs + (90 / 255) * (255 - bgs)
                    vals.append(float(np.abs(self.a[y0:y1, c].astype(float) - pred).mean()))
                if vals is None:
                    if "aset hilang" in str(method):
                        per_line.append((name, None, method))
                        n_skipped += 1
                    else:
                        per_line.append((name, None, method))
                        all_ok = False
                    continue
                m = float(np.mean(vals))
                per_line.append((name, m, src))
                if m > 3:
                    all_ok = False
        val_s = "; ".join("%s mean|d|=%.2f" % (n, v) if v is not None
                          else "%s: %s" % (n, m) for n, v, m in per_line)
        srcs = sorted({m for _, _, m in per_line if m})
        if n_skipped == len(lines):
            status = "SKIP"
        else:
            status = "PASS" if all_ok else "FAIL"
        self.add(30, status, val_s,
                 "mean|piksel garis - prediksi alpha| <= 3 per garis",
                 "prediksi = bg + 90/255*(255-bg); latar: %s; garis di "
                 "[coord, coord+1] (terukur)" % ("; ".join(srcs)))

    def rule44(self):
        diffs = {}
        for y in (150, 250, 350, 422, 500, 550):
            lk, rk = paper_edges_at_y(self.mn, y)
            if lk is None:
                diffs[y] = None
                continue
            diffs[y] = ((360 - lk) / 360 - (rk - 720) / 360) * 100
        worst = max(abs(diffs[y] - GRID_GOLDEN_DIFF_PP[y]) for y in diffs if diffs[y] is not None)
        ok = (worst <= 1.5 and diffs[350] is not None and diffs[422] is not None
              and abs(diffs[350]) <= 2.5 and abs(diffs[422]) <= 2.5)
        val_s = ", ".join("y%d %+.1f pp" % (y, diffs[y]) for y in diffs)
        self.add(44, "PASS" if ok else "FAIL", val_s,
                 "y350/422 |diff| <= 2,5 pp; semua tinggi dalam +-1,5 pp dari "
                 "golden v4 (-21,4/-12,2/-2,5/+1,9/+38,6/+45,3)",
                 "tepi kertas = run minRGB>180 (>=5 px); v4 terukur cocok "
                 "golden sampai <=0,3 pp")

    def rule47(self):
        borders, trans = self._paper_borders()
        ok = (all(t is not None and t <= 5 for t in trans)
              and all(b is not None and 15 <= b <= 20 for b in borders))
        self.add(47, "PASS" if ok else "FAIL",
                 "transisi kemeja->putih %s px; border %s px" % (trans, borders),
                 "transisi <=5 px; border 15-20 px (BUKAN fade 40 px)")

    # ================= tidak bisa diputuskan dari PNG saja =================
    def rule8_32(self):
        self.add(8, "SKIP", "pupil tidak terdeteksi andal dari PNG final",
                 "tengah mata (599,322) 9:16 / (596,321) 3:4 (audit, dari masker)",
                 "CC gelap menemukan massa rambut (1.708 px di (469,287)), "
                 "bukan pupil; argmin meleset 25-60 px. Butuh masker facecam.")
        self.add(32, "SKIP", "bergantung pada deteksi pupil (#8)",
                 "selisih CC vs argmin <=5 px",
                 "tidak dapat diukur tanpa #8")

    def rule17(self):
        # std tekstur kertas di pita kertas murni (di atas tepi bawah kertas)
        vals = []
        for x in range(400, 701, 5):
            pb = paper_bottom(self.mn, x)
            if pb is None:
                continue
            vals.append(self.a[pb - 9:pb - 2, x].min(axis=1))
        if vals:
            v = np.concatenate(vals)
            std = float(v.std())
            self.add(17, "INFO", "std minRGB pita kertas = %.2f (mean %.1f, n=%d)"
                     % (std, float(v.mean()), len(v)),
                     "harness: 1,0 <= std <= 3,0 (v4: 1,76); >1,0 = tidak datar",
                     "ambang korelasi tekstur BELUM DIKETAHUI di SPEC (A5) — "
                     "harness menetapkan proxy std ini; bukan gate")
        else:
            self.add(17, "SKIP", "pita kertas tidak ditemukan", "std 1,0-3,0", "")

    def rule27(self):
        self.add(27, "SKIP", "tidak ada ambang di SPEC",
                 "tidak ada sunset menembus wajah",
                 "butuh masker referensi; dari PNG final hanya bisa cek visual")

    def rule33(self):
        sub = {r["rule"]: r["status"] for r in self.results}
        need = [5, 7, 22, 25, 26, 28]
        ok = all(sub.get(r) == "PASS" for r in need)
        self.add(33, "INFO" if ok else "FAIL",
                 "sub-aturan terukur 5,7,22,25,26,28: %s"
                 % ", ".join("%d=%s" % (r, sub.get(r)) for r in need),
                 "gabungan #7,#22,#25,#26,#24,#17,#28,#5-spasi",
                 "#24 mata-manusia (dikeluarkan); #17 INFO (dihitung PASS bila "
                 "hadir); #5-spasi butuh OCR")

    def rule34(self):
        rows = []
        for y in (150, 250, 350, 422, 500, 550):
            lk, rk = paper_edges_at_y(self.mn, y)
            pw = (rk - lk + 1) if lk is not None else None
            grow = self.a[y]
            gray = ((np.abs(grow[:, 0] - grow[:, 1]) < 30)
                    & (np.abs(grow[:, 1] - grow[:, 2]) < 30)
                    & (self.mn[y] > 15) & (self.mn[y] < 240))
            r = longest_run(gray)
            bw = (r[1] - r[0] + 1) if r else None
            rows.append("y%d kertas %s / badan %s" % (y, pw, bw))
        self.add(34, "INFO", "; ".join(rows),
                 "kertas mengikuti lebar badan + margin kecil (angka per titik "
                 "BELUM DIKETAHUI di SPEC A6)",
                 "lebar kertas = run minRGB>180; lebar badan = gray-run")

    def rule41(self):
        self.add(41, "SKIP", "tidak ada mesin OCR (tesseract tidak terpasang)",
                 "0 kata subtitle terdeteksi di zona gameplay",
                 "zona gameplay di luar kartu/strip tidak bisa di-OCR; "
                 "pasang tesseract bila aturan ini mau di-gate")

    def run(self):
        for fn in (self.rule1, self.rule2_asset, self.rule3_26, self.rule5,
                   self.rule6, self.rule7, self.rule9, self.rule11, self.rule12,
                   self.rule13, self.rule14, self.rule15, self.rule18, self.rule19,
                   self.rule20, self.rule21, self.rule22, self.rule25, self.rule28,
                   self.rule30, self.rule44, self.rule47,
                   self.rule8_32, self.rule17, self.rule27, self.rule33,
                   self.rule34, self.rule41):
            fn()
        gated = [r for r in self.results if r["status"] in ("PASS", "FAIL")]
        n_pass = sum(1 for r in gated if r["status"] == "PASS")
        return n_pass, len(gated)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--png", required=True)
    ap.add_argument("--format", required=True, choices=["9x16", "3x4"])
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--sunset", default=DEFAULTS["sunset"])
    ap.add_argument("--gameplay", default=DEFAULTS["gameplay"])
    ap.add_argument("--asset-hd", default=DEFAULTS["asset_hd"])
    ap.add_argument("--watermark", default=DEFAULTS["watermark"])
    args = ap.parse_args()

    try:
        au = Auditor(args.png, args.format, {
            "sunset": args.sunset, "gameplay": args.gameplay,
            "asset_hd": args.asset_hd, "watermark": args.watermark})
    except Exception as e:
        print("ERROR: tidak bisa membaca PNG: %s" % e, file=sys.stderr)
        return 2
    n_pass, n_gated = au.run()
    gated22 = [r for r in au.results
               if r["rule"] in (1, 3, 5, 6, 7, 9, 11, 12, 13, 14, 15, 18, 19,
                                20, 21, 22, 25, 26, 28, 30, 44, 47)]
    n22 = sum(1 for r in gated22 if r["status"] == "PASS")
    report = {"png": args.png, "format": args.format,
              "gated_png_rules_pass": "%d/22" % n22,
              "decidable_pass": "%d/%d" % (n_pass, n_gated),
              "rules": au.results}
    if args.json:
        print(json.dumps(report, indent=2, default=str))
    else:
        print("PNG: %s (%s)" % (args.png, args.format))
        print("%-5s %-6s %-58s %s" % ("#", "STATUS", "NILAI TERUKUR", "AMBANG"))
        for r in au.results:
            print("#%-4s %-6s %-58s %s" % (r["rule"], r["status"], r["value"][:58],
                                           r["threshold"][:70]))
            if r["detail"]:
                print("      | %s" % r["detail"])
        print("Aturan PNG terukur: %d/22 PASS | semua yang bisa diputuskan: %d/%d"
              % (n22, n_pass, n_gated))
    return 0 if n_pass == n_gated else 1


if __name__ == "__main__":
    sys.exit(main())
