"""Makes view.png, the picture on the scenes of a monitor: a lake in the evening, only from numbers. Needs NumPy and Pillow."""
from pathlib import Path
import numpy as np
from PIL import Image

W, H, S = 600, 400, 2
w, h = W * S, H * S
rng = np.random.default_rng(11)
y, x = np.mgrid[0:h, 0:w].astype(np.float32)
u, v = x / w, y / h
C = lambda s: np.array([int(s[i:i + 2], 16) for i in (1, 3, 5)], np.float32) / 255
smooth = lambda a, b, t: (lambda q: q * q * (3 - 2 * q))(np.clip((t - a) / (b - a), 0, 1))
mix = lambda a, b, k: a + (b - a) * k[..., None]


def noise(px, py, seed):
    """Soft random hills between 0 and 1, repeated at finer sizes."""
    out, size, total = np.zeros_like(px), 1.0, 0.0
    for o in range(6):
        g = np.random.default_rng(seed + o).random((257, 257), np.float32)
        a, b = px * 2 ** o, py * 2 ** o
        i, j = np.floor(a).astype(int), np.floor(b).astype(int)
        s, t = a - i, b - j
        s, t = s * s * (3 - 2 * s), t * t * (3 - 2 * t)
        i, j = i % 256, j % 256
        out += size * ((g[j, i] * (1 - s) + g[j, i + 1] * s) * (1 - t) + (g[j + 1, i] * (1 - s) + g[j + 1, i + 1] * s) * t)
        total += size
        size *= 0.5
    return out / total


SHORE, SUN = 0.66, (0.66, 0.40)


def world(v):
    """The land and the sky at height v, for the picture and once more upside down for the lake."""
    c = mix(C("#2f6fc0"), C("#8fc0ea"), smooth(0.0, 0.34, v))
    c = mix(c, C("#ffd9a0"), smooth(0.22, 0.52, v))
    far = np.hypot((u - SUN[0]) * 1.5, v - SUN[1])
    clouds = smooth(0.50, 0.74, noise(u * 3.2 + 3, v * 11, 40)) * smooth(0.46, 0.12, np.abs(v - 0.16))
    c = mix(c, mix(C("#fff6ea"), C("#ffb98a"), smooth(0.05, 0.40, v)), clouds * 0.9)
    c = c + np.exp(-far * 7)[..., None] * C("#ffb45e") * 0.55 + smooth(0.040, 0.032, far)[..., None] * C("#fff4d0")
    for base, tall, wide, seed, dark, lit, haze in [(0.47, 0.30, 2.2, 7, "#6d7fa6", "#f3e6e2", 0.45), (0.57, 0.22, 3.0, 21, "#3f5f7a", "#c79a7c", 0.28), (0.645, 0.13, 4.0, 33, "#234b45", "#6f9a4e", 0.10)]:
        line = noise(u * wide + seed, u * 0 + 0.5, seed)
        top = base - tall * (line - 0.32) * 1.5
        inside = smooth(-0.0015, 0.0015, v - top)
        # Rock and snow: the side to the sun is light.
        rough = noise(u * wide * 5 + line * 3, v * 14, seed + 9)
        slope = np.gradient(rough + line * 1.4, axis=1) * w / 16
        side = np.clip(0.42 - slope * 0.55, 0, 1)
        body = mix(C(dark), C(lit), side * smooth(0.30, 0.0, v - top))
        body = mix(body, C("#ffd2a0"), np.clip(haze * smooth(0, 0.22, v - top) + 0.35 * haze, 0, 1))
        c = mix(c, body, inside)
    return c


def pines(c, foot, count, tall, tone, seed, up=1.0):
    r = np.random.default_rng(seed)
    for _ in range(count):
        at = r.random()
        # A clear view in the middle.
        if 0.30 < at < 0.86: continue
        high = tall * r.uniform(0.55, 1.1) * (1.25 if at < 0.3 else 1.0)
        t = (v - (foot - high)) / high
        edge = high * 0.20 * t * (0.72 + 0.28 * np.sin(t * 46 + r.random() * 6) + 0.25 * np.sin(u * 1037 + t * 60))
        c = mix(c, tone * r.uniform(0.75, 1.25), smooth(0.0012, -0.0012, np.abs(u - at) * w / h - edge) * (t > 0) * (v < foot))
    return c


c = world(v)
wave = (noise(u * 5, v * 90, 60) - 0.5) * 0.035 * smooth(SHORE, 1.0, v)
sea = world(np.clip(2 * SHORE - v + wave, 0, 1)) * 0.80 + C("#16324a") * 0.10
sea = sea + (np.exp(-np.abs(u - SUN[0]) * 16) * smooth(0.55, 0.75, noise(u * 6, v * 80, 70)))[..., None] * C("#ffcf8a") * 0.55
c = mix(c, sea, smooth(-0.001, 0.001, v - SHORE))
c = pines(c, SHORE + 0.004, 60, 0.10, C("#173a35"), 5)
# The near shore with a cabin whose window is lit.
near = 0.93 - 0.10 * smooth(0.45, 0.0, u) + 0.02 * noise(u * 9, u * 0 + 3, 80)
grass = mix(C("#14291f"), C("#3f6b35"), noise(u * 40, v * 60, 90) * smooth(0.16, 0.0, v - near))
c = pines(c, 0.955, 26, 0.46, C("#0e211c"), 15)
c = mix(c, grass, smooth(-0.002, 0.002, v - near))
a, b = 0.70, 0.905
wall = (np.abs(u - a) < 0.062) & (v > b - 0.075) & (v < b + 0.045)
c = np.where(wall[..., None], C("#6a3f2a") * (0.75 + 0.35 * ((y // (S * 3)) % 2))[..., None], c)
roof = (np.abs(u - a) * 0.95 < (v - (b - 0.165)) * 0.92) & (v < b - 0.072)
c = np.where(roof[..., None], C("#b8452f") * (0.8 + 0.25 * ((y // (S * 2)) % 2))[..., None], c)
c = np.where(((np.abs(u - a) < 0.017) & (np.abs(v - b + 0.018) < 0.026))[..., None], C("#ffd66b"), c)
c = np.clip(c, 0, 1) + rng.normal(0, 0.006, (h, w, 1))
img = Image.fromarray((np.clip(c, 0, 1) * 255).astype(np.uint8)).resize((W, H), Image.LANCZOS)
img.save(Path(__file__).with_name("view.png"), optimize=True)
