//! The legend of the full map: what its signs and lines stand for. A click on its
//! heading folds it away.

use egui::{Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::inks::DUSK;
use super::icons::{Icons, Kind};
use super::{GREY, INK, RIM, card, marker, patrols};

const ROW: f32 = 25.0;
const COLUMN: f32 = 146.0;
const HEADING: f32 = 32.0;

/// What it explains.
#[derive(Clone, Copy)]
enum Entry {
    /// The player's own mark.
    Player,
    /// The dots of the police.
    Police,
    Sign(Kind),
}

/// Draws it with its lower left corner at `corner`, for the signs of `kinds`, and for the police
/// if they are after him. Returns where it is.
pub(super) fn draw(ui: &Ui, corner: Pos2, icons: &mut Icons, kinds: &[Kind], police: bool, shut: &mut bool) -> Rect {
    let signs = kinds.iter().copied().map(Entry::Sign);
    let entries: Vec<Entry> = std::iter::once(Entry::Player).chain(police.then_some(Entry::Police)).chain(signs).collect();
    let rows = entries.len().div_ceil(2) as f32;
    let size = if *shut {
        vec2(96.0, HEADING)
    } else {
        vec2(2.0 * COLUMN + 16.0, HEADING + rows * ROW + 12.0 + 2.0 * 21.0 + 8.0)
    };
    let area = Rect::from_min_size(corner - vec2(0.0, size.y), size);
    // A click on it does not reach the map below.
    ui.interact(area, ui.scope_id().with("legend"), Sense::click_and_drag());
    let heading = Rect::from_min_size(area.min, vec2(area.width(), HEADING));
    let fold = ui
        .interact(heading, ui.scope_id().with("legend heading"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if fold.clicked() {
        *shut = !*shut;
    }
    let painter = ui.painter();
    card(painter, area, 12.0);
    painter.text(heading.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, "Legend", FontId::proportional(14.0), INK);
    // An arrow head: down while open, up while folded.
    let middle = heading.right_center() - vec2(17.0, 0.0);
    let tip = if *shut { -3.0 } else { 3.0 };
    painter.add(Shape::line(
        vec![middle + vec2(-5.0, -tip), middle + vec2(0.0, tip), middle + vec2(5.0, -tip)],
        Stroke::new(1.6, GREY),
    ));
    if *shut {
        return area;
    }
    let top = area.top() + HEADING;
    for (number, entry) in entries.iter().enumerate() {
        let at = pos2(
            area.left() + 8.0 + COLUMN * (number % 2) as f32 + 13.0,
            top + ROW * (number / 2) as f32 + 0.5 * ROW,
        );
        let name = match *entry {
            Entry::Player => {
                marker(painter, 0.0, 0.8, |offset| at + offset);
                "You are here"
            }
            Entry::Police => {
                patrols::sample(painter, at, ui.input(|it| it.time) as f32);
                "Police"
            }
            Entry::Sign(kind) => {
                // A pin stands on its tip, so it goes a little lower.
                let (at, size) = if kind == Kind::Destination { (at + vec2(0.0, 9.0), 20.0) } else { (at, 18.0) };
                icons.draw(painter, kind, at, size, 1.0);
                kind.label()
            }
        };
        painter.text(at + vec2(18.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(12.5), INK);
    }
    // The lines of the map, on the colour of its ground.
    let lines = top + rows * ROW + 12.0;
    painter.line_segment(
        [pos2(area.left() + 12.0, lines - 7.0), pos2(area.right() - 12.0, lines - 7.0)],
        Stroke::new(1.0, RIM),
    );
    painter.rect_filled(
        Rect::from_min_max(pos2(area.left() + 6.0, lines - 2.0), pos2(area.right() - 6.0, lines + 2.0 * 21.0)),
        7.0,
        Color32::from_rgb(96, 100, 108),
    );
    for (number, (name, rank)) in [("Highway", Some(3)), ("Main road", Some(2)), ("Street", Some(1)), ("Path", None)]
        .into_iter()
        .enumerate()
    {
        let from = pos2(
            area.left() + 12.0 + COLUMN * (number % 2) as f32,
            lines + 21.0 * (number / 2) as f32 + 9.0,
        );
        let ends = [from, from + vec2(24.0, 0.0)];
        match rank {
            Some(rank) => {
                let (fill, side, _) = DUSK.roads[rank];
                painter.line_segment(ends, Stroke::new(8.0, side));
                painter.line_segment(ends, Stroke::new(5.0, fill));
            }
            None => {
                painter.extend(Shape::dashed_line(&ends, Stroke::new(2.0, INK), 3.5, 2.5));
            }
        }
        painter.text(from + vec2(32.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(12.5), INK);
    }
    area
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton};

    #[test]
    fn a_click_on_its_heading_folds_the_legend_away_and_back() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(900.0, 600.0));
        let mut icons = Icons::default();
        let mut shut = false;
        let mut frame = |events: Vec<Event>, shut: &mut bool| {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let mut area = Rect::NOTHING;
            let mut output = ctx.run_ui(input, |ui| area = draw(ui, pos2(14.0, 548.0), &mut icons, &[Kind::Fuel], false, shut));
            output.textures_delta.clear();
            area
        };
        let mut click = |shut: &mut bool| {
            let at = frame(Vec::new(), shut).min + vec2(40.0, 15.0);
            let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            frame(vec![Event::PointerMoved(at), button(true)], shut);
            frame(vec![button(false)], shut);
            frame(Vec::new(), shut)
        };
        let folded = click(&mut shut);
        assert!(shut);
        assert_eq!(folded.height(), HEADING);
        let open = click(&mut shut);
        assert!(!shut && open.height() > 2.0 * HEADING);
    }
}
