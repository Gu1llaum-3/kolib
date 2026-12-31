//! Choosing the font, with each name written in its own font and the page previewed below.

use super::*;
use crate::FontFace as ShownFont;
use crate::fonts::{self, FontFace};

/// What fits above the preview, and the image of a name. As in `ui/kolib.slint`.
const PER_PAGE: usize = 4;
const NAME: (f32, f32) = (300., 50.);
const NAME_BODY: f32 = 20.;

#[derive(Default)]
pub(super) struct FontChoice {
    all_marks: Vec<FontFace>,
    names_fr: Vec<Option<slint::Image>>,
    page: usize,
}

impl<M: Device> App<M> {
    #[cfg(test)]
    pub fn font_names(&self) -> Vec<String> {
        self.fonts.all_marks.iter().map(|p| p.name.clone()).collect()
    }

    /// Reads the directory again every time: a font may have been copied since launch.
    pub(super) fn open_fonts(&mut self) {
        let all_marks = fonts::all_marks(&self.directories.books.join("fonts"));
        if all_marks != self.fonts.all_marks {
            self.fonts = FontChoice { names_fr: vec![None; all_marks.len()], all_marks, page: 0 };
        }
        let chosen = self.fonts.all_marks.iter().position(|p| p.name == self.text.font_face.name);
        self.fonts.page = chosen.unwrap_or(0) / PER_PAGE;
        self.fill_fonts();
    }

    pub(super) fn turn_fonts(&mut self, n: i32) {
        self.fonts.page = self.fonts.page.saturating_add_signed(n as isize);
        self.fill_fonts();
    }

    pub(super) fn choose_font(&mut self, i: i32) {
        let Some(p) = self.fonts.all_marks.get(i as usize) else { return };
        if *p == self.text.font_face {
            return;
        }
        self.text.font_face = p.clone();
        self.text_changed();
        self.fill_fonts();
    }

    fn fill_fonts(&mut self) {
        let size = (self.px(NAME.0), self.px(NAME.1));
        let directory = self.directories.data.join("engine");
        let c = &mut self.fonts;
        let pages = c.all_marks.len().div_ceil(PER_PAGE).max(1);
        c.page = c.page.min(pages - 1);
        let here = c.page * PER_PAGE..((c.page + 1) * PER_PAGE).min(c.all_marks.len());
        let mut list = vec![];
        for i in here {
            let p = &c.all_marks[i];
            if c.names_fr[i].is_none()
                && let Some(l) = &self.reading
            {
                match l.font_name(p, &directory, NAME_BODY, size) {
                    Ok(grey) => c.names_fr[i] = Some(ink_image(&grey, size.0, size.1)),
                    Err(e) => eprintln!("Font name not drawn: {} ({e})", p.name),
                }
            }
            list.push(ShownFont {
                id: i as i32,
                name: c.names_fr[i].clone().unwrap_or_default(),
                note: p.note().into(),
                chosen: p.name == self.text.font_face.name,
            });
        }
        self.ui.set_fonts(ModelRc::new(VecModel::from(list)));
        self.ui.set_font_page(c.page as i32);
        self.ui.set_font_pages(pages as i32);
        self.cause = Cause::Screen;
    }
}

/// Black of varying transparency, which the interface can invert under the finger.
fn ink_image(grey: &[u8], l: u32, h: u32) -> slint::Image {
    let mut image = SharedPixelBuffer::<slint::Rgba8Pixel>::new(l, h);
    for (p, g) in image.make_mut_slice().iter_mut().zip(grey) {
        *p = slint::Rgba8Pixel::new(0, 0, 0, 255 - g);
    }
    slint::Image::from_rgba8(image)
}
