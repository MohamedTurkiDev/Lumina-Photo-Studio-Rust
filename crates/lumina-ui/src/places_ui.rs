use crate::tokens::Palette;
use eframe::egui::{self, Color32, Pos2, Rounding, Stroke, Vec2};
use lumina_db::PlaceCluster;

pub fn show_places_view(ui: &mut egui::Ui, clusters: &[PlaceCluster], pal: Palette) -> Option<Vec<i64>> {
    if clusters.is_empty() {
        ui.label("No geotagged photos with GPS coordinates found in your library yet.");
        return None;
    }

    // Offline Vector GPS Pin Map Canvas
    let map_h = 220.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), map_h), egui::Sense::hover());
    ui.painter().rect(rect, Rounding::same(12.0), pal.surface, Stroke::new(1.0_f32, pal.separator));

    // Subtle lat/lon grid lines
    for i in 1..4 {
        let y = rect.top() + (rect.height() * i as f32 / 4.0);
        ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0_f32, pal.separator));
    }
    for i in 1..6 {
        let x = rect.left() + (rect.width() * i as f32 / 6.0);
        ui.painter().line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0_f32, pal.separator));
    }

    for c in clusters {
        let nx = ((c.lon + 180.0) / 360.0).clamp(0.03, 0.97) as f32;
        let ny = ((90.0 - c.lat) / 180.0).clamp(0.06, 0.94) as f32;
        let pos = Pos2::new(rect.left() + nx * rect.width(), rect.top() + ny * rect.height());
        let r = (7.0 + (c.media_ids.len() as f32).sqrt() * 2.5).min(20.0);
        ui.painter().circle_filled(pos, r, pal.accent);
        ui.painter().text(
            pos,
            egui::Align2::CENTER_CENTER,
            c.media_ids.len().to_string(),
            egui::FontId::proportional(10.5),
            Color32::WHITE,
        );
    }

    ui.add_space(10.0);
    let mut selected_ids: Option<Vec<i64>> = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for c in clusters {
            ui.horizontal(|ui| {
                ui.strong(&c.label);
                ui.label(format!("({:.3}, {:.3}) · {} photo(s)", c.lat, c.lon, c.media_ids.len()));
                if ui.button("View Photos").clicked() {
                    selected_ids = Some(c.media_ids.clone());
                }
            });
            ui.separator();
        }
    });
    selected_ids
}