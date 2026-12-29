//! The red and yellow of the Kilat counter, with the same controls as the other shops.
use egui::{Align2, Color32, Rect, Ui, pos2, vec2};
use studio_play::{
    dining::{Menu, PAGES},
    purse::written,
};

use super::{banner, hint, minimap};
use crate::ui::bold;

const GOLD: Color32 = Color32::from_rgb(255, 207, 53);
const INK: Color32 = Color32::from_rgb(28, 22, 21);
const WHITE: Color32 = Color32::from_rgb(255, 249, 234);
const WIDE: f32 = 420.0;

pub fn draw(ui: &Ui, menu: &Menu, cash: i64, sign: &mut Option<egui::TextureHandle>) {
    let whole = ui.max_rect();
    let unit = banner::unit(whole.height()).min(whole.width() / (WIDE + 100.0)).min(whole.height() / 650.0);
    let corner = pos2(minimap::corner(whole).left(), whole.top() + 0.12 * whole.height());
    let at = |x, y| corner + vec2(x, y) * unit;
    let p = ui.painter();
    let strip = |top, high, colour| {
        p.rect_filled(Rect::from_min_size(at(0., top), vec2(WIDE, high) * unit), 0., colour);
    };
    let label = |x, y, align, words: &str, size, colour| {
        p.text(at(x, y), align, words, bold(size * unit), colour);
    };
    // Use the restaurant's own shopfront sign from the top of its atlas.
    let sign = sign.get_or_insert_with(|| {
        let image = studio_assets::Image::decode(include_bytes!("../../../../assets/town/stores/kilat.jpg")).expect("Kilat atlas");
        let size = [image.width as usize, image.height as usize * 160 / 1024];
        let pixels = &image.pixels[..size[0] * size[1]];
        ui.ctx().load_texture("Kilat", egui::ColorImage::from_rgba_unmultiplied(size, bytemuck::cast_slice(pixels)), egui::TextureOptions::LINEAR)
    });
    p.image(sign.id(), Rect::from_min_max(corner, at(WIDE, 82.)), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
    strip(82., 46., INK);
    let width = WIDE / PAGES.len() as f32;
    for (i, (title, _)) in PAGES.iter().enumerate() {
        label((i as f32 + 0.5) * width, 105., Align2::CENTER_CENTER, title, 17., if i == menu.page { GOLD } else { WHITE });
    }
    let items = PAGES[menu.page].1;
    let mut top = 128.;
    for (i, item) in items.iter().enumerate() {
        let chosen = i == menu.row;
        strip(top, 46., if chosen { GOLD } else { Color32::from_black_alpha(220) });
        let colour = if chosen { INK } else { WHITE };
        label(18., top + 23., Align2::LEFT_CENTER, item.name, 19., colour);
        label(WIDE - 18., top + 23., Align2::RIGHT_CENTER, &written(item.price), 18., colour);
        top += 46.;
    }
    strip(top, 104., INK);
    let item = &items[menu.row];
    let effect = format!("Up to +{}% health", item.health);
    label(18., top + 25., Align2::LEFT_CENTER, &effect, 17., WHITE);
    label(WIDE - 18., top + 25., Align2::RIGHT_CENTER, &format!("Cash  {}", written(cash)), 17., WHITE);
    if let Some(receipt) = &menu.receipt {
        label(WIDE / 2., top + 73., Align2::CENTER_CENTER, receipt, 17., GOLD);
        return;
    }
    let action = if cash < item.price {
        "Not enough cash"
    } else if item.drink {
        "[E|A] Buy & drink"
    } else {
        "[E|A] Buy & eat"
    };
    let keys = |y, words: &str| hint::centred(p, at(WIDE / 2., y), hint::keyed(words, &bold(16. * unit), WHITE));
    keys(top + 72., &format!("{action}      [Esc|B] Leave"));
    strip(top + 108., 48., INK);
    keys(top + 132., "[↑] [↓] Choose      [←] [→] Category");
}
