#!/usr/bin/env python3
"""Makes the books in demo/books. Public domain texts, covers drawn here.

Needs cairosvg and Pillow. The files are in the repository: only run this again to change them.
"""
import html, io, os, zipfile
from pathlib import Path
import cairosvg
from PIL import Image

OUTPUT = Path(__file__).parent.parent / "demo/books"
BOOKS = [
    ("Le Tour du monde en 80 jours", "Jules Verne", "#23508f", "<circle cx='150' cy='215' r='95' fill='#e8c34a'/><path d='M55 215h190M150 120v190M72 165h156M72 265h156' stroke='#23508f' stroke-width='5'/>",
     ["En l’année 1872, la maison portant le numéro 7 de Saville-row, Burlington Gardens — maison dans laquelle Shéridan mourut en 1814 —, était habitée par Phileas Fogg, esq., l’un des membres les plus singuliers et les plus remarqués du Reform-Club de Londres, bien qu’il semblât prendre à tâche de ne rien faire qui pût attirer l’attention.",
      "À l’un des plus grands orateurs qui honorent l’Angleterre, succédait donc ce Phileas Fogg, personnage énigmatique, dont on ne savait rien, sinon que c’était un fort galant homme et l’un des plus beaux gentlemen de la haute société anglaise."]),
    ("Voyage au centre de la Terre", "Jules Verne", "#8c3b20", "<path d='M0 150q75-30 150 0t150 0v80q-75 30-150 0t-150 0z' fill='#d98a3d'/><path d='M0 300q75-30 150 0t150 0v150H0z' fill='#4a1a14'/><circle cx='150' cy='350' r='30' fill='#ffd34d'/>", []),
    ("Vingt mille lieues sous les mers", "Jules Verne", "#0f4a5c", "<ellipse cx='150' cy='230' rx='110' ry='34' fill='#c9d6d8'/><circle cx='205' cy='224' r='12' fill='#0f4a5c'/><path d='M40 230l-26-30v60z' fill='#c9d6d8'/>", []),
    ("Frankenstein", "Mary Shelley", "#17231d", "<path d='M168 110L96 240h52l-28 120 104-160h-58l44-90z' fill='#b6e05a'/>", []),
    ("Carmilla", "J. Sheridan Le Fanu", "#7a0f24", "<circle cx='180' cy='200' r='86' fill='#f7e3d8'/><circle cx='214' cy='180' r='80' fill='#7a0f24'/>", []),
    ("La Guerre des mondes", "H. G. Wells", "#3b3f4a", "<ellipse cx='150' cy='180' rx='70' ry='26' fill='#e0e0e0'/><path d='M100 195L60 380M150 205v175M200 195l40 185' stroke='#e0e0e0' stroke-width='9'/>", []),
    ("La Machine à explorer le temps", "H. G. Wells", "#d08a1c", "<g fill='none' stroke='#40210a'><circle cx='150' cy='230' r='95' stroke-width='6'/><circle cx='150' cy='230' r='60' stroke-width='14'/></g><path d='M150 230v-90M150 230l55 30' stroke='#40210a' stroke-width='9'/>", []),
    ("Le Fantôme de l’Opéra", "Gaston Leroux", "#1c1c24", "<path d='M90 160h120v80q0 90-60 110q-60-20-60-110z' fill='#f2f2f2'/><circle cx='125' cy='220' r='13'/><circle cx='175' cy='220' r='13'/>", []),
]
SERIES = {
    "Voyage au centre de la Terre": ("Voyages extraordinaires", 3),
    "Vingt mille lieues sous les mers": ("Voyages extraordinaires", 6),
    "Le Tour du monde en 80 jours": ("Voyages extraordinaires", 11),
}
SUMMARIES = {
    "Le Tour du monde en 80 jours": "<p>Phileas Fogg parie sa fortune qu’il fera le tour du monde en quatre-vingts jours.</p><p>Il part le soir même avec Passepartout, son domestique, sans savoir qu’un policier les suit.</p>",
    "Carmilla": "<p>Dans un château isolé de Styrie, Laura s’ennuie auprès de son père. Un accident de voiture leur confie une jeune inconnue, belle et languissante.</p><p>Leur amitié grandit, et des jeunes filles des environs se mettent à mourir.</p>"
    # Long enough to fill two pages: many real summaries are.
    + "".join(f"<p>{n}. {t}</p>" for n, t in enumerate([
        "La nuit, Laura croit voir une grande ombre au pied de son lit. Au matin, elle se sent lasse, et personne ne sait dire pourquoi. Son père fait venir un médecin, qui parle à voix basse et ne répond pas à ses questions.",
        "Carmilla se lève tard, mange à peine et ne veut rien dire de sa famille. Quand un enterrement passe devant le château, elle se bouche les oreilles et tremble de colère.",
        "Un marchand ambulant propose des amulettes contre un mal qui court le pays. Les deux jeunes filles en achètent chacune une, et en rient ensemble.",
        "On rapporte au château de vieux tableaux nettoyés. L’un d’eux, daté de 1698, a le visage de Carmilla, jusqu’au grain de beauté sur la gorge.",
        "Un vieux général, ami de la famille, arrive en deuil de sa nièce. Il raconte comment une inconnue, reçue un soir de bal, est restée chez lui pendant que l’enfant dépérissait.",
        "Les deux récits se ressemblent trop. Tous partent vers les ruines d’un village abandonné, où dort la dernière des comtesses de Karnstein.",
        "Paru en 1872, vingt-cinq ans avant Dracula, ce court roman a donné au vampire son visage le plus doux, et l’un des plus inquiétants.",
        "Laura écrit son histoire des années plus tard. Certains soirs, elle croit encore entendre le pas léger de Carmilla devant la porte du salon.",
    ], 1)),
}
COMICS = [
    ("Le Phare, tome 1", "#4a6b8c", "<path d='M125 400l14-230h24l14 230z' fill='#fff'/><path d='M150 150L300 90v130z' fill='#ffe27a'/>", 2),
    ("Le Phare, tome 2", "#23384c", "<path d='M125 400l14-230h24l14 230z' fill='#fff'/><path d='M150 150L0 90v130z' fill='#ffe27a'/>", 20),
]


def meta(title):
    m = ""
    if title in SERIES:
        name, volume = SERIES[title]
        m += f'<meta name="calibre:series" content="{name}"/><meta name="calibre:series_index" content="{volume}"/>'
    if title in SUMMARIES:
        m += f"<dc:description>{html.escape(SUMMARIES[title], quote=False)}</dc:description>"
    return m


def cover(title, author, background, drawing):
    words, lines = title.split(), [""]
    for w in words:
        if len(lines[-1]) + len(w) > 16:
            lines.append("")
        lines[-1] = (lines[-1] + " " + w).strip()
    t = "".join(f"<text x='22' y='{44 + i * 30}' font-size='26' font-weight='700' fill='#fff' font-family='DejaVu Sans'>{l}</text>" for i, l in enumerate(lines))
    svg = f"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 300 450'><rect width='300' height='450' fill='{background}'/>{drawing}{t}<text x='22' y='430' font-size='16' fill='#fff' font-family='DejaVu Sans'>{author}</text></svg>"
    png = cairosvg.svg2png(svg.encode(), output_width=600)
    f = io.BytesIO()
    Image.open(io.BytesIO(png)).convert("RGB").save(f, "JPEG", quality=82)
    return f.getvalue()


def write(path, files, day):
    # Fixed dates: the same script gives the same files.
    with zipfile.ZipFile(path, "w") as z:
        for name, content in files:
            i = zipfile.ZipInfo(name, (2026, 12, 30, 12, 0, 0))
            i.compress_type = zipfile.ZIP_STORED if name == "mimetype" else zipfile.ZIP_DEFLATED
            z.writestr(i, content)
    os.utime(path, (1798600000 - day * 86400,) * 2)


OUTPUT.mkdir(parents=True, exist_ok=True)
for n, (title, author, background, drawing, text) in enumerate(BOOKS):
    paragraphs = "".join(f"<p>{p}</p>" for p in text or [f"{title} : livre de démonstration."])
    write(OUTPUT / f"{author} - {title}.epub", [
        ("mimetype", "application/epub+zip"),
        ("META-INF/container.xml", '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/livre.opf" media-type="application/oebps-package+xml"/></rootfiles></container>'),
        ("OEBPS/livre.opf", f'<?xml version="1.0" encoding="UTF-8"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">kolib-demo-{n}</dc:identifier><dc:title>{title}</dc:title><dc:creator>{author}</dc:creator><dc:language>fr</dc:language>{meta(title)}</metadata><manifest><item id="c" href="couverture.jpg" media-type="image/jpeg" properties="cover-image"/><item id="t" href="texte.xhtml" media-type="application/xhtml+xml"/><item id="n" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/></manifest><spine><itemref idref="t"/></spine></package>'),
        ("OEBPS/nav.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="texte.xhtml">Chapitre I</a></li></ol></nav></body></html>'),
        ("OEBPS/texte.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml" lang="fr"><head><title>{title}</title></head><body><h1>Chapitre I</h1>{paragraphs}</body></html>'),
        ("OEBPS/couverture.jpg", cover(title, author, background, drawing)),
    ], n)
for title, background, drawing, day in COMICS:
    write(OUTPUT / f"{title}.cbz", [(f"{i:03}.jpg", cover(title if i == 1 else f"Page {i}", "", background, drawing)) for i in range(1, 4)], day)
print(len(BOOKS) + len(COMICS), "books in", OUTPUT)
