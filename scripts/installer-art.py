"""Genera las imágenes del instalador con la estética de flylabs.cl (marco Stacia).

Uso: python scripts/installer-art.py
Salida: src-tauri/windows/sidebar.bmp (164x314), panel-s/m/l.bmp (panel del instalador) y header.bmp
(150x57), BMP de 24 bits como pide NSIS.
Se dibuja a 4x y se reduce, para bordes suaves.
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri" / "windows"
LOGO = ROOT / "ui" / "assets" / "fly-hub-logo.png"

BG = (6, 24, 30)
SURFACE = (12, 37, 47)
INK = (243, 248, 252)
MUTED = (177, 199, 208)
TURQ = (101, 222, 213)
BLUE = (194, 223, 248)
VIOLET = (212, 198, 255)
HUD = (88, 150, 165)
S = 4  # escala de dibujo


def font(size, bold=True):
    candidates = [ROOT / "ui" / "assets" / "commissioner.woff2", Path("C:/Windows/Fonts/bahnschrift.ttf"),
                  Path("C:/Windows/Fonts/segoeuib.ttf" if bold else "C:/Windows/Fonts/segoeui.ttf")]
    for c in candidates:
        try:
            f = ImageFont.truetype(str(c), size * S)
            if c.suffix == ".woff2":
                axes = f.get_variation_axes()
                f.set_variation_by_axes([680 if bold else 420] + [a["default"] for a in axes[1:]])
            elif c.name == "bahnschrift.ttf":
                f.set_variation_by_name("Bold" if bold else "Regular")
            return f
        except Exception:
            continue
    return ImageFont.load_default()


def vgradient(w, h, top, bottom):
    img = Image.new("RGB", (w, h), top)
    d = ImageDraw.Draw(img)
    for y in range(h):
        t = y / max(1, h - 1)
        d.line([(0, y), (w, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)))
    return img


def stacia(d, w, h, inset, cut, color, width):
    """Marco con esquinas cortadas y la pestaña superior característica."""
    i, c = inset * S, cut * S
    tab = int(w * 0.42)
    pts = [(i, i + c), (i + c, i), (tab, i), (tab + 6 * S, i + 5 * S), (w - i - c, i + 5 * S), (w - i, i + 5 * S + c),
           (w - i, h - i - c * 2), (w - i - c * 2, h - i), (i + c, h - i), (i, h - i - c)]
    d.line(pts + [pts[0]], fill=color, width=width * S, joint="curve")


def sidebar():
    w, h = 164 * S, 314 * S
    img = vgradient(w, h, SURFACE, BG)
    d = ImageDraw.Draw(img)
    # Trazas de circuito: tres líneas paralelas al marco, como en la web.
    for k, col in enumerate([HUD, (54, 98, 110), (38, 72, 82)]):
        stacia(d, w, h, 7 + k * 3, 12, col, 1)
    # Acentos: barra violeta arriba, turquesa abajo y en el lado.
    d.line([(int(w * 0.46), 12 * S), (int(w * 0.74), 12 * S)], fill=VIOLET, width=2 * S)
    d.line([(int(w * 0.55), h - 10 * S), (w - 26 * S, h - 10 * S)], fill=TURQ, width=2 * S)
    d.line([(10 * S, 70 * S), (10 * S, 104 * S)], fill=TURQ, width=2 * S)
    # Logo con un halo suave.
    logo = Image.open(LOGO).convert("RGBA").resize((92 * S, 92 * S), Image.LANCZOS)
    glow = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse([w // 2 - 50 * S, 62 * S, w // 2 + 50 * S, 162 * S], fill=(101, 222, 213, 70))
    glow = glow.filter(ImageFilter.GaussianBlur(26 * S))
    img = Image.alpha_composite(img.convert("RGBA"), glow)
    img.alpha_composite(logo, (w // 2 - 46 * S, 66 * S))
    d = ImageDraw.Draw(img)
    d.text((w // 2, 186 * S), "Fly Hub", font=font(24), fill=INK, anchor="mm")
    d.text((w // 2, 208 * S), "ILUMINACIÓN RGB", font=font(9, bold=False), fill=TURQ, anchor="mm")
    d.line([(w // 2 - 22 * S, 224 * S), (w // 2 + 22 * S, 224 * S)], fill=HUD, width=1 * S)
    d.text((w // 2, 286 * S), "FLY LABS", font=font(10), fill=MUTED, anchor="mm")
    big = img.convert("RGB")
    big.resize((164, 314), Image.LANCZOS).save(OUT / "sidebar.bmp")
    # Panel izquierdo del instalador propio: tres tamaños para pantallas al 100 %, 150 % y 200 %.
    for name, height in (("panel-s", 360), ("panel-m", 540), ("panel-l", 720)):
        width = round(height * 164 / 314)
        big.resize((width, height), Image.LANCZOS).save(OUT / f"{name}.bmp")


def header():
    w, h = 150 * S, 57 * S
    img = Image.new("RGB", (w, h), BG)
    d = ImageDraw.Draw(img)
    d.line([(0, h - 2 * S), (w, h - 2 * S)], fill=HUD, width=1 * S)
    d.line([(w - 62 * S, h - 2 * S), (w - 20 * S, h - 2 * S)], fill=TURQ, width=2 * S)
    d.line([(w - 40 * S, 6 * S), (w - 12 * S, 6 * S)], fill=VIOLET, width=2 * S)
    logo = Image.open(LOGO).convert("RGBA").resize((38 * S, 38 * S), Image.LANCZOS)
    img = img.convert("RGBA")
    img.alpha_composite(logo, (w - 52 * S, 10 * S))
    d = ImageDraw.Draw(img)
    d.text((w - 58 * S, 29 * S), "Fly Hub", font=font(15), fill=INK, anchor="rm")
    img.convert("RGB").resize((150, 57), Image.LANCZOS).save(OUT / "header.bmp")


if __name__ == "__main__":
    sidebar()
    header()
    print("Listo:", OUT / "sidebar.bmp", OUT / "header.bmp")
