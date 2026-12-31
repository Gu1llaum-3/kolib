// The small part of crengine-ng that Kolib needs, as C functions Rust can call.
// Everything is called from a single thread: crengine keeps settings shared by the whole program.

#include <ft2build.h>
#include FT_FREETYPE_H
#include <hb-ot.h>

#include <crhyphman.h>
#include <crlog.h>
#include <ldomdoccache.h>
#include <ldomdocument.h>
#include <ldomnodecallback.h>
#include <ldomxrange.h>
#include <lvdocview.h>
#include <lvdocviewprops.h>
#include <lvfntman.h>
#include <lvgraydrawbuf.h>
#include <lvimg.h>
#include <lvrend.h>
#include <lvtocitem.h>

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <initializer_list>
#include <string>
#include <vector>

// Crengine does not install the header of this class. Same declaration, in the same order: `outils/moteur.sh` pins the
// engine version, so check this again if it changes.
class LVImageDecoderCallback
{
public:
	virtual ~LVImageDecoderCallback() { }
	virtual void OnStartDecode(LVImageSource* image) = 0;
	virtual bool OnLineDecoded(LVImageSource* image, int y, lUInt32* line) = 0;
	virtual void OnEndDecode(LVImageSource* image, bool errors) = 0;
};

// The name crengine gives to a font, also missing from its headers.
lString8 familyName(FT_Face face);

/// Keeps the largest image found.
class LargestImage: public ldomNodeCallback
{
public:
	LVImageSourceRef image;
	void look(ldomNode* n) {
		if (!n || !n->isElement())
			return;
		LVImageSourceRef i = n->getObjectImageSource();
		if (!i.isNull() && (image.isNull() || area(i) > area(image)))
			image = i;
	}
	void onText(ldomXRange*) override { }
	bool onElement(ldomXPointerEx* p) override {
		look(p->getNode());
		return true;
	}

private:
	static int64_t area(LVImageSourceRef i) {
		return (int64_t)i->GetWidth() * i->GetHeight();
	}
};

/// Writes the image in grey as it is decoded, each square of `step` pixels reduced to one: a full colour image would not
/// always fit in the Kobo's memory.
class GreyWriter: public LVImageDecoderCallback
{
	uint8_t* grey;
	const int l, h, step;
	std::vector<uint32_t> sums;

public:
	bool whole_page = false;
	GreyWriter(uint8_t* grey, int l, int h, int step) : grey(grey), l(l), h(h), step(step), sums(l) { }
	void OnStartDecode(LVImageSource*) override { }
	bool OnLineDecoded(LVImageSource*, int y, lUInt32* line) override {
		if (y / step >= h)
			return true;
		for (int x = 0; x < l * step; x++) {
			const uint32_t c = line[x], empty = c >> 24; // in crengine, 255 is transparent
			const uint32_t lightness = (((c >> 16) & 255) * 77 + ((c >> 8) & 255) * 150 + (c & 255) * 29) >> 8;
			sums[x / step] += (lightness * (255 - empty) + 255 * empty) / 255;
		}
		if (y % step == step - 1) {
			for (int x = 0; x < l; x++)
				grey[(size_t)(y / step) * l + x] = sums[x] / (step * step);
			std::fill(sums.begin(), sums.end(), 0);
			whole_page = y / step == h - 1;
		}
		return true;
	}
	void OnEndDecode(LVImageSource*, bool) override { }
};

static LVImageSourceRef image_of(LVDocView* v, int32_t page) {
	LargestImage p;
	LVRef<ldomXRange> r = v->getPageDocumentRange(page);
	if (r.isNull())
		return p.image;
	r->forEach(&p);
	// The walk stops before the end, and sees nothing when the page is only an image.
	p.look(r->getStart().getNode());
	p.look(r->getEnd().getNode());
	return p.image;
}

extern "C" {

struct Settings {
	int32_t width, height;
	int32_t side_margin, top_margin, bottom_margin;
	int32_t body; // text height, in pixels
	int32_t line_spacing; // as a percentage
	int32_t justified;
	int32_t advanced; // the font has rules that only full HarfBuzz shaping applies
};

/// Used when the chosen font lacks a glyph.
static const char* const FALLBACK = "Literata";

/// Crengine keeps these settings for the whole program, and uses them again when drawing the open book.
struct SharedState {
	std::string font_face;
	bool advanced, justified;
	void place_at() const {
		const lString8 name(font_face.c_str());
		const shaping_mode_t mode = advanced ? SHAPING_MODE_HARFBUZZ : SHAPING_MODE_HARFBUZZ_LIGHT;
		if (fontMan->GetShapingMode() != mode)
			fontMan->SetShapingMode(mode);
		fontMan->SetFallbackFontFaces(lString8(FALLBACK));
		for (css_font_family_t f : { css_ff_serif, css_ff_sans_serif, css_ff_cursive, css_ff_fantasy, css_ff_monospace })
			setGenericFontFamilyFace(f, name);
		gRenderJustify = justified;
	}
};
static SharedState of_book;

/// `hyphenation` is the directory of the hyphenation rules.
bool engine_prepare(const char* font_face, const char* hyphenation) {
	CRLog::setStderrLogger();
	CRLog::setLogLevel(CRLog::LL_FATAL);
	if (!InitFontManager(lString8::empty_str, false) || !fontMan->RegisterFont(lString8(font_face)))
		return false;
	// Before any dictionary, the list already holds three without rules: "none", "algorithmic" and "soft hyphens".
	return HyphMan::initDictionaries(Utf8ToUnicode(hyphenation)) && HyphMan::getDictList()->length() > 3;
}

/// Makes a font available. Does nothing if it already is.
void engine_add_font(const char* file_path) {
	fontMan->RegisterFont(lString8(file_path));
}

/// Reads a font's details without making it available: its name, and whether it changes letters depending on their
/// neighbours, like fonts that embolden the start of words. Returns the name's length, 0 if the file is unsuitable.
int32_t engine_font_info(const char* file_path, char* output, int32_t place, bool* advanced) {
	FT_Library ft;
	if (FT_Init_FreeType(&ft))
		return 0;
	int32_t n = 0;
	FT_Face face;
	if (!FT_New_Face(ft, file_path, 0, &face)) {
		if (FT_IS_SCALABLE(face) && face->family_name && FT_Get_Char_Index(face, 'e')) {
			const lString8 name = familyName(face);
			if (name.length() <= place) {
				memcpy(output, name.c_str(), name.length());
				n = name.length();
			}
		}
		FT_Done_Face(face);
	}
	FT_Done_FreeType(ft);
	*advanced = false;
	hb_blob_t* b = hb_blob_create_from_file(file_path);
	hb_face_t* f = hb_face_create(b, 0);
	hb_tag_t t[64];
	unsigned read_count = 64;
	for (unsigned start = 0; read_count == 64 && !*advanced; start += read_count) {
		hb_ot_layout_table_get_feature_tags(f, HB_OT_TAG_GSUB, start, &read_count, t);
		*advanced = std::find(t, t + read_count, HB_TAG('c', 'a', 'l', 't')) != t + read_count;
	}
	hb_face_destroy(f);
	hb_blob_destroy(b);
	return n;
}

/// Reads the list of laid-out books again: the preparation, a separate program, may have added some.
/// Without a cache a book can still be read: it is only laid out again each time it is opened.
void engine_reload_cache(const char* cache, int64_t place) {
	ldomDocCache::init(Utf8ToUnicode(cache), (lvsize_t)place);
}

/// Hyphenation language when a page does not state its own, which is the case for nearly every kepub.
/// Crengine would fall back to English.
static lString32& language() {
	static lString32 l("fr");
	return l;
}

static LVDocView* create(const char* css, const char* font_face, const Settings* r) {
	SharedState{ font_face, r->advanced != 0, r->justified != 0 }.place_at();
	LVDocView* v = new LVDocView(8, true);
	v->setStyleSheet(lString8(css));
	v->setMinFontSize(8);
	v->setMaxFontSize(320);
	CRPropRef p = LVCreatePropsContainer();
	const lString8 name(font_face);
	for (const char* c : { PROP_FONT_FACE, PROP_STATUS_FONT_FACE, PROP_GENERIC_SERIF_FONT_FACE,
						   PROP_GENERIC_SANS_SERIF_FONT_FACE, PROP_GENERIC_CURSIVE_FONT_FACE,
						   PROP_GENERIC_FANTASY_FONT_FACE, PROP_GENERIC_MONOSPACE_FONT_FACE })
		p->setString(c, name);
	p->setString(PROP_FALLBACK_FONT_FACES, FALLBACK);
	p->setInt(PROP_FONT_SIZE, r->body);
	p->setInt(PROP_FONT_ANTIALIASING, font_aa_all);
	p->setInt(PROP_FONT_HINTING, (int)HINTING_MODE_DISABLED);
	p->setInt(PROP_FONT_SHAPING, (int)(r->advanced ? SHAPING_MODE_HARFBUZZ : SHAPING_MODE_HARFBUZZ_LIGHT));
	p->setInt(PROP_FONT_KERNING_ENABLED, 1);
	p->setInt(PROP_STATUS_LINE, 0); // Kolib draws the reading status itself
	p->setInt(PROP_LANDSCAPE_PAGES, 1);
	p->setInt(PROP_TEXTLANG_HYPHENATION_ENABLED, 1);
	p->setString(PROP_TEXTLANG_MAIN_LANG, language());
	// When off, crengine replaces the requested language with that of its default dictionary, English.
	p->setInt(PROP_TEXTLANG_EMBEDDED_LANGS_ENABLED, 1);
	p->setInt(PROP_FOOTNOTES, 1);
	// Any lower and the words of tight lines run together.
	p->setInt(PROP_FORMAT_MIN_SPACE_CONDENSING_PERCENT, 80);
	v->propsApply(p);
	// Built for greyscale, crengine starts from a black background.
	v->setBackgroundColor(0xFFFFFF);
	v->setTextColor(0x000000);
	// Not through the properties: crengine snaps those to the values of its own list.
	v->setDefaultInterlineSpace(r->line_spacing);
	v->setPageMargins(lvRect(r->side_margin, r->top_margin, r->side_margin, r->bottom_margin));
	v->setPageHeaderInfo(0);
	v->setViewMode(DVM_PAGES, 1);
	v->Resize(r->width, r->height);
	return v;
}

LVDocView* engine_open(const char* book, const char* css, const char* font_face, const Settings* r) {
	of_book = SharedState{ font_face, r->advanced != 0, r->justified != 0 };
	LVDocView* v = create(css, font_face, r);
	typedef std::chrono::steady_clock Clock;
	const Clock::time_point start = Clock::now();
	if (!v->LoadDocument(book)) {
		delete v;
		return nullptr;
	}
	const Clock::time_point read_at = Clock::now();
	const lString32 announced = v->getLanguage();
	language() = announced.empty() ? lString32("fr") : announced;
	CRPropRef p = LVCreatePropsContainer();
	p->setString(PROP_TEXTLANG_MAIN_LANG, language());
	v->propsApply(p);
	v->Render();
	const Clock::time_point rendered = Clock::now();
	// Saves the layout: the next opening will be much shorter.
	v->swapToCache();
	const auto ms = [](Clock::duration d) { return (int)std::chrono::duration_cast<std::chrono::milliseconds>(d).count(); };
	printf("File read in %d ms, laid out in %d ms, cache in %d ms.\n", ms(read_at - start), ms(rendered - read_at), ms(Clock::now() - rendered));
	fflush(stdout);
	return v;
}

int32_t engine_pages(LVDocView* v) {
	return v->getPageCount();
}

bool engine_draw(LVDocView* v, int32_t page, uint8_t* grey, int32_t width, int32_t height) {
	if (page < 0 || page >= v->getPageCount())
		return false;
	v->goToPage(page);
	LVGrayDrawBuf image(width, height, 8, grey);
	image.Clear(0xFFFFFF);
	v->Draw(image, false);
	return true;
}

/// Original size of the largest image on the page. False if there is none.
bool engine_image_size(LVDocView* v, int32_t page, int32_t* width, int32_t* height) {
	LVImageSourceRef i = image_of(v, page);
	if (i.isNull())
		return false;
	*width = i->GetWidth();
	*height = i->GetHeight();
	return *width > 0 && *height > 0;
}

/// The same image, `step` times smaller.
bool engine_image(LVDocView* v, int32_t page, int32_t step, uint8_t* grey) {
	LVImageSourceRef i = image_of(v, page);
	if (i.isNull())
		return false;
	GreyWriter e(grey, i->GetWidth() / step, i->GetHeight() / step, step);
	i->Decode(&e);
	return e.whole_page;
}

/// Copies `s` into `output` and returns its length, 0 if there is not enough room.
static int32_t give_back(const lString32& s, char* output, int32_t place) {
	const lString8 u = UnicodeToUtf8(s);
	if (u.length() > place)
		return 0;
	memcpy(output, u.c_str(), u.length());
	return u.length();
}

/// Position of the start of the page in the text: it stays valid when the layout changes. Returns its length, 0 if none.
int32_t engine_position(LVDocView* v, int32_t page, char* output, int32_t place) {
	v->goToPage(page);
	const ldomXPointer p = v->getBookmark();
	if (p.isNull())
		return 0;
	return give_back(p.toString(), output, place);
}

/// Page of a position, -1 if it no longer exists in this book.
int32_t engine_page(LVDocView* v, const char* position_mark) {
	const ldomXPointer p = v->getDocument()->createXPointer(Utf8ToUnicode(position_mark));
	return p.isNull() ? -1 : v->getBookmarkPage(p);
}

/// The text of a page, one paragraph per line.
int32_t engine_text(LVDocView* v, int32_t page, char* output, int32_t place) {
	return give_back(v->getPageText(false, page), output, place);
}

/// Yields the text of the book piece by piece: the piece number, and whether it starts a paragraph. Hidden text is
/// left out.
void engine_texts(LVDocView* v, void (*yield_text)(void*, int32_t, bool, const char*, int32_t), void* a) {
	ldomXPointerEx p(v->getDocument()->getRootNode(), 0);
	ldomNode* block = nullptr;
	while (p.nextVisibleText()) {
		ldomNode* b = p.getThisBlockNode();
		const lString8 t = UnicodeToUtf8(p.getNode()->getText());
		yield_text(a, p.getNode()->getDataIndex(), b != block, t.c_str(), t.length());
		block = b;
	}
}

static ldomXPointer place(LVDocView* v, int32_t piece, int32_t sign) {
	ldomNode* n = v->getDocument()->getTinyNode(piece);
	return n ? ldomXPointer(n, sign) : ldomXPointer();
}

int32_t engine_page_of(LVDocView* v, int32_t piece, int32_t sign) {
	return v->getBookmarkPage(place(v, piece, sign));
}

/// Where these words are on the page: four numbers per line of text touched. Returns the number of lines.
int32_t engine_frames(LVDocView* v, int32_t page, const int32_t* words, int32_t* frames_of, int32_t place_frames) {
	const ldomXPointer start = place(v, words[0], words[1]), end = place(v, words[2], words[3]);
	if (start.isNull() || end.isNull())
		return 0;
	v->goToPage(page);
	LVArray<lvRect> all_of;
	ldomXRange(start, end).getSegmentRects(all_of);
	int32_t n = 0;
	for (int i = 0; i < all_of.length() && n < place_frames; i++) {
		lvPoint a = all_of[i].topLeft(), b = all_of[i].bottomRight();
		// A word split at the bottom of a page continues on the next one.
		if (!v->docToWindowPoint(a) || !v->docToWindowPoint(b, true))
			continue;
		const int32_t c[4] = { a.x, a.y, b.x, b.y };
		memcpy(frames_of + 4 * n++, c, sizeof c);
	}
	return n;
}

/// Letter size and line height at the start of the page, in pixels: books often impose their own.
/// Zero height: the font's own.
void engine_text_look(LVDocView* v, int32_t page, int32_t* body, int32_t* line) {
	*body = *line = 0;
	v->goToPage(page);
	const ldomXPointer p = v->getBookmark();
	ldomNode* n = p.isNull() ? nullptr : p.getNode();
	while (n && !n->isElement())
		n = n->getParentNode();
	if (!n || n->getStyle().isNull() || n->getFont().isNull())
		return;
	*body = n->getFont()->getSize();
	const css_length_t l = n->getStyle()->line_height;
	if (l.type != css_val_unspecified || l.value != css_generic_normal)
		*line = lengthToPx(n, l, *body, *body, true);
}

/// An entry of the table of contents, in book order. Returns its length, -1 after the last one.
int32_t engine_chapter(LVDocView* v, int32_t number_label, char* output, int32_t place, int32_t* depth, int32_t* page) {
	LVPtrVector<LVTocItem, false> all_of;
	v->getFlatToc(all_of);
	if (number_label < 0 || number_label >= all_of.length())
		return -1;
	*depth = all_of[number_label]->getLevel();
	*page = all_of[number_label]->getPage();
	return give_back(all_of[number_label]->getName(), output, place);
}

/// Draws the start of a small document with other settings, without touching the open book.
bool engine_preview(const char* document, const char* css, const char* font_face, const Settings* r, uint8_t* grey) {
	LVDocView* v = create(css, font_face, r);
	const bool good = v->LoadDocument(document);
	if (good) {
		v->Render();
		engine_draw(v, 0, grey, r->width, r->height);
	}
	delete v;
	of_book.place_at();
	return good;
}

void engine_close(LVDocView* v) {
	delete v;
}
}
