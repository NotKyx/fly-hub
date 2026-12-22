"""Genera las imágenes y las letras del instalador.

Uso: python scripts/installer-art.py      (necesita Pillow, fonttools y brotli)
Salida en src-tauri/windows:
  art/<escala>/  panel apagado y encendido, botones y casilla, para pantallas al 100, 125, 150 y 200 %
  art/*.ttf      la letra de Fly Hub con los caracteres que usa el instalador
  header.bmp     cabecera del desinstalador
El panel son cuatro módulos de RAM: el instalador descubre la versión encendida de abajo arriba.
"""
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri" / "windows"
ART = OUT / "art"
LOGO = ROOT / "ui" / "assets" / "fly-hub-logo.png"
FONT = ROOT / "ui" / "assets" / "commissioner.woff2"

BG = (6, 24, 30)
SURFACE = (12, 37, 47)
RAISE = (24, 59, 71)
INK = (243, 248, 252)
TURQ = (101, 222, 213)
VIOLET = (212, 198, 255)
HUD = (88, 150, 165)
STICKS = [(0, 232, 205), (0, 140, 255), (124, 76, 255), (255, 48, 160)]
PANEL = (300, 460)  # tamaño al 100 %
S = 4  # se dibuja a 4x y se reduce, para bordes suaves


def box(*v):
    return [round(x * S) for x in v]


def gradient(w, h, top, bottom):
    column = Image.new("RGB", (1, h))
    for y in range(h):
        t = y / max(1, h - 1)
        column.putpixel((0, y), tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)))
    return column.resize((w, h))


def panel():
    w, h = PANEL[0] * S, PANEL[1] * S
    off = gradient(w, h, SURFACE, BG)
    glow = Image.new("RGB", (w, h))
    core = Image.new("RGB", (w, h))
    d, g, c = ImageDraw.Draw(off), ImageDraw.Draw(glow), ImageDraw.Draw(core)
    for i, color in enumerate(STICKS):
        x, top, bottom = 34 + i * 60, 104 - i * 14, 420 - i * 14
        # Disipador: cara, canto con luz y dos cortes en diagonal.
        d.rounded_rectangle(box(x, top, x + 46, bottom), 5 * S, fill=(15, 44, 55))
        d.rounded_rectangle(box(x + 1, top + 1, x + 45, bottom - 1), 4 * S, fill=(20, 54, 66))
        d.rectangle(box(x + 24, top + 8, x + 41, bottom - 34), fill=(16, 46, 57))
        for k in range(3):
            y = top + 70 + k * 74
            d.polygon(box(x + 24, y, x + 41, y - 14, x + 41, y - 4, x + 24, y + 10), fill=(26, 66, 79))
        # Contactos dorados abajo.
        for k in range(9):
            d.rectangle(box(x + 5 + k * 4, bottom - 14, x + 7.5 + k * 4, bottom - 5), fill=(94, 92, 66))
        # Barra de luz.
        bar = box(x + 7, top + 10, x + 17, bottom - 24)
        d.rounded_rectangle(bar, 5 * S, fill=(38, 74, 86))
        g.rounded_rectangle(bar, 5 * S, fill=color)
        c.rounded_rectangle(bar, 5 * S, fill=color)
        c.rounded_rectangle(box(x + 10, top + 15, x + 14, bottom - 29), 2 * S, fill=tuple(v + (255 - v) * 7 // 10 for v in color))
    wide = glow.filter(ImageFilter.GaussianBlur(30 * S)).point(lambda v: min(255, round(v * 1.15)))
    near = glow.filter(ImageFilter.GaussianBlur(7 * S)).point(lambda v: round(v * .75))
    lit = ImageChops.screen(ImageChops.screen(off, wide), near)
    on_bar = core.convert("L").point(lambda v: 255 if v else 0)
    lit.paste(core.filter(ImageFilter.GaussianBlur(S)), (0, 0), on_bar)
    # El borde derecho se funde con el fondo de la ventana, para que no se note el corte.
    fade = Image.new("L", (w, 1), 255)
    for x in range(w):
        fade.putpixel((x, 0), max(0, min(255, round((w - 1 - x) / (46 * S) * 255))))
    fade = fade.resize((w, h))
    flat = Image.new("RGB", (w, h), BG)
    return Image.composite(off, flat, fade), Image.composite(lit, flat, fade)


def shape(w, h, radius, fill, line=None):
    img = Image.new("RGB", (w * S, h * S), BG)
    ImageDraw.Draw(img).rounded_rectangle([0, 0, w * S - 1, h * S - 1], radius * S, fill=fill, outline=line, width=S if line else 0)
    return img


def check(on):
    img = shape(20, 20, 5, TURQ if on else SURFACE, None if on else HUD)
    if on:
        ImageDraw.Draw(img).line(box(5.5, 10.5, 8.7, 13.7, 14.5, 7), fill=BG, width=round(2.2 * S), joint="curve")
    return img


def letters():
    """Dos pesos fijos con nombre propio: Windows los carga solo para el instalador."""
    for name, weight in (("Fly Hub Texto", 420), ("Fly Hub Titulo", 640)):
        font = TTFont(FONT)
        font.flavor = None
        axes = {a.axisTag: a.defaultValue for a in font["fvar"].axes}
        font = instancer.instantiateVariableFont(font, {**axes, "wght": weight})
        options = subset.Options(layout_features=["kern"], name_IDs=["*"], notdef_outline=True)
        sub = subset.Subsetter(options)
        sub.populate(unicodes=[*range(0x20, 0x7F), *range(0xA0, 0x100), 0x2026])
        sub.subset(font)
        for record in list(font["name"].names):
            if record.nameID in (1, 4, 6, 16, 17, 2, 3, 25):
                font["name"].removeNames(nameID=record.nameID)
        for ident, value in ((1, name), (2, "Regular"), (3, name), (4, name), (6, name.replace(" ", ""))):
            font["name"].setName(value, ident, 3, 1, 0x409)
        font["OS/2"].usWeightClass = 400
        font["OS/2"].fsSelection = 0x40
        font["head"].macStyle = 0
        font.save(ART / f"{name.split()[-1].lower()}.ttf")


def header():
    w, h = 150 * S, 57 * S
    img = Image.new("RGB", (w, h), BG)
    d = ImageDraw.Draw(img)
    for i, color in enumerate(STICKS):
        d.rectangle([i * w // 4, h - 2 * S, (i + 1) * w // 4, h], fill=color)
    font = ImageFont.truetype(str(ART / "titulo.ttf"), 15 * S)
    d.text((w - 58 * S, 28 * S), "Fly Hub", font=font, fill=INK, anchor="rm")
    logo = Image.open(LOGO).convert("RGBA").resize((38 * S, 38 * S), Image.LANCZOS)
    img.paste(logo, (w - 52 * S, 9 * S), logo)
    img.resize((150, 57), Image.LANCZOS).save(OUT / "header.bmp")


if __name__ == "__main__":
    ART.mkdir(exist_ok=True)
    off, on = panel()
    logo = Image.open(LOGO).convert("RGBA")
    pieces = {
        "off": off, "on": on, "check-on": check(True), "check-off": check(False),
        "main": shape(168, 44, 11, TURQ), "main-hover": shape(168, 44, 11, (150, 238, 231)),
        "side": shape(116, 44, 11, RAISE), "side-hover": shape(116, 44, 11, (38, 84, 99)),
        "logo": Image.new("RGB", (52 * S, 52 * S), BG),
    }
    big = logo.resize((52 * S, 52 * S), Image.LANCZOS)
    pieces["logo"].paste(big, (0, 0), big)
    for scale in (100, 125, 150, 200):
        folder = ART / str(scale)
        folder.mkdir(exist_ok=True)
        for name, img in pieces.items():
            size = tuple(v // S * scale // 100 for v in img.size)
            img.resize(size, Image.LANCZOS).save(folder / f"{name}.bmp")
    letters()
    header()
    print("Listo:", ART)
