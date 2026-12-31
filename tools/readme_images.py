#!/usr/bin/env python3
"""Draws the pictures of the README, from real screens of Kolib, into docs/images.

Needs Pillow, resvg_py and a built Kolib (`cargo build`). Usage: readme_images.py WORK_DIR
Books are made here with public domain titles; the one being read is downloaded from Project Gutenberg.
"""
import html, io, json, os, re, shutil, subprocess, sys, zipfile
from pathlib import Path
import resvg_py
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
WORK = Path(sys.argv[1]).resolve()
OUTPUT = ROOT / "docs/images"
FONTS = [str(p) for p in (ROOT / "fonts").glob("*.ttf")]
READ = "Around the World in Eighty Days"
GUTENBERG = "https://www.gutenberg.org/cache/epub/103/pg103.txt"

STARS = "".join(f"<circle cx='{(i * 73) % 290 + 5}' cy='{(i * 47) % 300 + 5}' r='{1 + i % 3 * .6}'/>" for i in range(34))
# title in lines, author, background, ink, where the title goes, drawing, series
BOOKS = [
    (["Around", "the World in", "Eighty Days"], "Jules Verne", "#e9e4d8", "#1c1c1c", "top",
     "<g fill='none' stroke='#1c1c1c' stroke-width='3'><circle cx='150' cy='290' r='92' fill='#c9c1ae'/><ellipse cx='150' cy='290' rx='40' ry='92'/><path d='M150 198v184M58 290h184M72 243h156M72 337h156'/></g><path d='M30 330C80 190 210 170 262 214' fill='none' stroke='#1c1c1c' stroke-width='4' stroke-dasharray='2 11' stroke-linecap='round'/><circle cx='264' cy='216' r='9' fill='#1c1c1c'/>", ("Extraordinary Voyages", 11)),
    (["Dracula"], "Bram Stoker", "#161616", "#f4f4f4", "bottom",
     f"<g fill='#8a8a8a'>{STARS}</g><circle cx='150' cy='165' r='88' fill='#f0f0f0'/><path d='M150 150c-10-16-22-16-30-4-22-14-52-8-72 18 22-6 38 0 46 14 12-10 26-8 34 8l22 26 22-26c8-16 22-18 34-8 8-14 24-20 46-14-20-26-50-32-72-18-8-12-20-12-30 4z' fill='#161616'/>", None),
    (["Frankenstein"], "Mary Shelley", "#f1f1f1", "#111", "bottom",
     "<path d='M182 30L84 208h58l-34 118 122-176h-62l46-120z' fill='#111'/>", None),
    (["Carmilla"], "J. Sheridan Le Fanu", "#3a3a3a", "#fff", "top",
     "<circle cx='150' cy='270' r='104' fill='#efefef'/><circle cx='188' cy='246' r='92' fill='#3a3a3a'/><g fill='#efefef'><circle cx='214' cy='206' r='3'/><circle cx='190' cy='286' r='2.4'/><circle cx='236' cy='262' r='3.4'/></g>", None),
    (["The Phantom", "of the Opera"], "Gaston Leroux", "#101010", "#fff", "bottom",
     "<path d='M66 96q84-46 168 0v92q0 96-84 134-84-38-84-134z' fill='#f5f5f5'/><path d='M92 168q26-26 50 2-26 18-50-2zM158 170q24-28 50-2-24 20-50 2z' fill='#101010'/><path d='M150 188l-10 40h20zM118 262q32 16 64 0' fill='none' stroke='#9a9a9a' stroke-width='4'/>", None),
    (["The War of", "the Worlds"], "H. G. Wells", "#bdbdbd", "#141414", "top",
     "<circle cx='226' cy='196' r='34' fill='#e6e6e6'/><g fill='#141414'><ellipse cx='136' cy='232' rx='62' ry='22'/><ellipse cx='136' cy='216' rx='30' ry='20'/></g><path d='M96 240L58 398M134 252l6 146M176 240l44 158' stroke='#141414' stroke-width='6' fill='none'/><path d='M194 236l110 34v20z' fill='#f7f7f7'/>", None),
    (["Twenty Thousand", "Leagues Under", "the Seas"], "Jules Verne", "#2b2b2b", "#fff", "top",
     "<circle cx='150' cy='288' r='92' fill='#dcdcdc'/><circle cx='150' cy='288' r='74' fill='#565656'/><path d='M94 300q28-40 72-34 36 4 48 30-14 22-50 22-44 2-70-18zM84 280l22 18-20 20z' fill='#efefef'/><circle cx='188' cy='290' r='5' fill='#2b2b2b'/><g fill='#2b2b2b'><circle cx='150' cy='205' r='4'/><circle cx='150' cy='371' r='4'/><circle cx='67' cy='288' r='4'/><circle cx='233' cy='288' r='4'/></g>", ("Extraordinary Voyages", 6)),
    (["The Time", "Machine"], "H. G. Wells", "#fafafa", "#111", "bottom",
     "<g fill='none' stroke='#111'><circle cx='150' cy='176' r='112' stroke-width='3'/><circle cx='150' cy='176' r='84' stroke-width='10'/><circle cx='150' cy='176' r='54' stroke-width='3'/><circle cx='150' cy='176' r='28' stroke-width='10'/></g><path d='M150 176V72M150 176l62 36' stroke='#111' stroke-width='8' stroke-linecap='round'/>", None),
    (["Treasure", "Island"], "R. L. Stevenson", "#d9d2c2", "#1c1c1c", "top",
     "<path d='M40 384c40-60 10-110 66-130s50 60 96 40 20-76 40-92' fill='none' stroke='#1c1c1c' stroke-width='5' stroke-dasharray='14 12'/><path d='M218 168l46 46M264 168l-46 46' stroke='#1c1c1c' stroke-width='13'/>", None),
    (["Journey to", "the Center of", "the Earth"], "Jules Verne", "#efefef", "#111", "top",
     "<g fill='none'><circle cx='150' cy='450' r='250' fill='#cfcfcf'/><circle cx='150' cy='450' r='196' fill='#9b9b9b'/><circle cx='150' cy='450' r='140' fill='#565656'/><circle cx='150' cy='450' r='82' fill='#161616'/></g><path d='M150 200v196' stroke='#111' stroke-width='4' stroke-dasharray='3 10' stroke-linecap='round'/>", ("Extraordinary Voyages", 3)),
    (["The Invisible", "Man"], "H. G. Wells", "#8f8f8f", "#fff", "bottom",
     "<path d='M78 148h144l-18-20-14-74h-80l-14 74z' fill='#161616'/><g fill='#161616'><circle cx='118' cy='204' r='25'/><circle cx='182' cy='204' r='25'/></g><path d='M118 204h64' stroke='#161616' stroke-width='7'/><path d='M76 320q74-60 148 0' fill='none' stroke='#fff' stroke-width='6'/>", None),
]
COMICS = [
    ("The Lighthouse, volume 1", "#6f6f6f", "<path d='M150 176L310 96v120z' fill='#f4f4f4'/><path d='M122 420l16-226h24l16 226z' fill='#fff'/><path d='M130 300h40M126 356h48' stroke='#222' stroke-width='16'/><rect x='134' y='160' width='32' height='34' fill='#222'/><path d='M130 160l20-24 20 24z' fill='#222'/>"),
    ("The Lighthouse, volume 2", "#262626", f"<g fill='#aaa'>{STARS}</g><path d='M150 176L-10 96v120z' fill='#dedede'/><path d='M122 420l16-226h24l16 226z' fill='#fff'/><path d='M130 300h40M126 356h48' stroke='#222' stroke-width='16'/><rect x='134' y='160' width='32' height='34' fill='#777'/><path d='M130 160l20-24 20 24z' fill='#777'/>"),
]


def cover(lines, author, background, ink, place, drawing):
    size = min(40, 262 / max(len(line) for line in lines) / 0.54)
    first = 24 + size * 0.85 if place == "top" else 408 - (len(lines) - 1) * size * 1.02
    title = "".join(f"<text x='22' y='{first + i * size * 1.02:.1f}' font-size='{size:.1f}' font-weight='800' font-family='Bricolage Grotesque'>{html.escape(line)}</text>" for i, line in enumerate(lines))
    svg = (f"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 300 450'><rect width='300' height='450' fill='{background}'/>{drawing}"
           f"<g fill='{ink}'>{title}<text x='22' y='434' font-size='15' font-family='Figtree'>{html.escape(author)}</text></g></svg>")
    png = bytes(resvg_py.svg_to_bytes(svg_string=svg, width=600, font_files=FONTS, skip_system_fonts=True))
    out = io.BytesIO()
    Image.open(io.BytesIO(png)).convert("RGB").save(out, "JPEG", quality=90)
    return out.getvalue()


def text_of_the_book():
    """[(title, [paragraph])] of the book being read."""
    copy = WORK / "book.txt"
    if not copy.exists():
        subprocess.run(["curl", "-fsS", "-o", copy, GUTENBERG], check=True)
    text = copy.read_text("utf-8-sig").replace("\r", "")
    text = text[text.index("*** START"):text.index("*** END")]
    parts = re.split(r"\n\n+CHAPTER ([IVXL]+)\.?\n", text)
    chapters = []
    for number, body in zip(parts[1::2], parts[2::2]):
        paragraphs = [re.sub(r"\s+", " ", p).strip() for p in re.split(r"\n\n+", body)]
        paragraphs = [re.sub(r"_([^_]+)_", r"\1", p) for p in paragraphs if p]
        if len(paragraphs) > 4:
            chapters.append((f"Chapter {number}", paragraphs[1:]))
    assert len(chapters) == 37, len(chapters)
    return chapters


def write(path, files, day):
    with zipfile.ZipFile(path, "w") as z:
        for name, content in files:
            z.writestr(zipfile.ZipInfo(name, (2026, 12, 30, 12, 0, 0)), content)
    os.utime(path, (1798600000 - day * 86400,) * 2)


def make_books(directory):
    shutil.rmtree(directory, ignore_errors=True)
    directory.mkdir(parents=True)
    for n, (lines, author, *look, drawing, series) in enumerate(BOOKS):
        title = " ".join(lines)
        chapters = text_of_the_book() if title == READ else [("Chapter I", [title + "."])]
        body = "".join(f"<h2 id='c{i}'>{name}</h2>" + "".join(f"<p>{html.escape(p)}</p>" for p in ps) for i, (name, ps) in enumerate(chapters))
        toc = "".join(f"<li><a href='t.xhtml#c{i}'>{name}</a></li>" for i, (name, _) in enumerate(chapters))
        meta = f"<meta name='calibre:series' content='{series[0]}'/><meta name='calibre:series_index' content='{series[1]}'/>" if series else ""
        write(directory / f"{author} - {title}.epub", [
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", "<?xml version='1.0'?><container version='1.0' xmlns='urn:oasis:names:tc:opendocument:xmlns:container'><rootfiles><rootfile full-path='b.opf' media-type='application/oebps-package+xml'/></rootfiles></container>"),
            ("b.opf", f"<?xml version='1.0' encoding='UTF-8'?><package xmlns='http://www.idpf.org/2007/opf' version='3.0' unique-identifier='id'><metadata xmlns:dc='http://purl.org/dc/elements/1.1/'><dc:identifier id='id'>kolib-readme-{n}</dc:identifier><dc:title>{title}</dc:title><dc:creator>{author}</dc:creator><dc:language>en</dc:language>{meta}</metadata><manifest><item id='c' href='c.jpg' media-type='image/jpeg' properties='cover-image'/><item id='t' href='t.xhtml' media-type='application/xhtml+xml'/><item id='n' href='n.xhtml' media-type='application/xhtml+xml' properties='nav'/></manifest><spine><itemref idref='t'/></spine></package>"),
            ("n.xhtml", f"<html xmlns='http://www.w3.org/1999/xhtml' xmlns:epub='http://www.idpf.org/2007/ops'><body><nav epub:type='toc'><ol>{toc}</ol></nav></body></html>"),
            ("t.xhtml", f"<html xmlns='http://www.w3.org/1999/xhtml' lang='en'><head><title>{title}</title></head><body>{body}</body></html>"),
            ("c.jpg", cover(lines, author, *look, drawing)),
        ], n)
    for n, (title, background, drawing) in enumerate(COMICS):
        name, volume = title.split(", ")
        pages = [cover([name, volume.capitalize()], "", background, "#fff", "top", drawing)] * 3
        write(directory / f"{title}.cbz", [(f"{i:03}.jpg", p) for i, p in enumerate(pages)], 4 + 9 * n)


def screens(books):
    data, output = WORK / "data", WORK / "screens"
    for d in (data, output):
        shutil.rmtree(d, ignore_errors=True)
    data.mkdir()
    (data / "preferences.json").write_text('{"language": "English"}')
    name = {" ".join(b[0]): f"{b[1]} - {' '.join(b[0])}.epub" for b in BOOKS}
    (data / "state.json").write_text(json.dumps({
        "books": {
            name[READ]: {"fraction": 0.42, "read_at": 1798600000, "chapter": "Chapter XVII", "pages_left": 256},
            name["Carmilla"]: {"fraction": 0.22, "read_at": 1798500000},
            "The Lighthouse, volume 1.cbz": {"fraction": 0.6, "read_at": 1798400000},
        },
        "pile": [name[t] for t in ("Frankenstein", "Dracula", "The Time Machine", "Treasure Island", "The Phantom of the Opera")],
    }))
    subprocess.run([ROOT / "target/debug/kolib", "screenshots", output, "--books", books, "--data", data], cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
    return output


PAPER, INK, SOFT = (239, 236, 228), (24, 24, 24), (92, 90, 84)


def font(name, size, weight=None):
    f = ImageFont.truetype(str(ROOT / "fonts" / name), size)
    if weight:
        axes = [a["default"] for a in f.get_variation_axes()]
        for i, a in enumerate(f.get_variation_axes()):
            if a["name"] in (b"Weight", "Weight"):
                axes[i] = weight
        f.set_variation_by_axes(axes)
    return f


def reader(screen, width):
    """A screen inside a plain e-reader. Drawn four times larger, for smooth corners."""
    side, chin = round(width * 0.055), round(width * 0.13)
    w, h = width - 2 * side, round((width - 2 * side) * 4 / 3)
    size = (width, h + side + chin)
    mask = Image.new("L", (size[0] * 4, size[1] * 4))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0] * 4 - 1, size[1] * 4 - 1), width * 0.2, fill=255)
    out = Image.new("RGBA", size, (38, 38, 38, 255))
    out.paste(Image.open(screen).convert("RGB").resize((w, h), Image.LANCZOS), (side, side))
    out.putalpha(mask.resize(size, Image.LANCZOS))
    return out


def card(size):
    """Rounded paper: reads the same on GitHub's light and dark themes."""
    mask = Image.new("L", (size[0] * 2, size[1] * 2))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0] * 2 - 1, size[1] * 2 - 1), 56, fill=255)
    out = Image.new("RGBA", size, PAPER + (255,))
    out.putalpha(mask.resize(size, Image.LANCZOS))
    return out


def save(image, name):
    image.quantize(128, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).save(OUTPUT / name, optimize=True)


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    make_books(WORK / "books")
    shots = screens(WORK / "books")
    hero = card((1760, 1010))
    d = ImageDraw.Draw(hero)
    d.text((880, 118), "Kolib", INK, font("BricolageGrotesque.ttf", 128, 800), "mm")
    d.text((880, 222), "Just your books, on your Kobo.", SOFT, font("Literata.ttf", 44), "mm")
    side, middle = [reader(shots / f"{s}.png", 480) for s in ("books", "menu")], reader(shots / "home.png", 580)
    hero.alpha_composite(side[0], (90, 380))
    hero.alpha_composite(side[1], (1190, 380))
    hero.alpha_composite(middle.crop((0, 0, 580, 1010 - 290)), (590, 290))
    corners = card(hero.size).getchannel("A")
    hero.putalpha(corners)
    save(hero, "hero.png")
    for name, pair in {"reading": ("reading-next", "text"), "library": ("books-list", "tbr"), "games": ("sudoku-new", "crowns")}.items():
        c = card((1760, 1130))
        for i, s in enumerate(pair):
            c.alpha_composite(reader(shots / f"{s}.png", 700), (120 + i * 820, 70))
        save(c, f"{name}.png")


main()
