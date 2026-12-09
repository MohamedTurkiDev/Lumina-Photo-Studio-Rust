use lumina_db::{EventsAndMemoriesRepository, MediaItem};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct SuggestedEvent {
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub item_count: usize,
}

/// Groups active media by calendar day clusters (>= 3 items) and persists new suggested events.
pub fn detect_and_save_events(
    items: &[MediaItem],
    events_repo: &EventsAndMemoriesRepository,
) -> Vec<SuggestedEvent> {
    let mut by_day: BTreeMap<String, Vec<&MediaItem>> = BTreeMap::new();
    for it in items {
        let day = it.date_taken.get(..10).unwrap_or("unknown").to_string();
        if day != "unknown" {
            by_day.entry(day).or_default().push(it);
        }
    }

    let existing = events_repo.list_events().unwrap_or_default();
    let mut created = Vec::new();

    for (day, group) in by_day {
        if group.len() < 3 {
            continue;
        }
        let loc = group
            .iter()
            .filter_map(|m| m.location_label.as_deref())
            .find(|s| !s.trim().is_empty())
            .unwrap_or("");
        let name = if loc.is_empty() {
            format!("Moments on {day}")
        } else {
            format!("{loc} ({day})")
        };

        let already = existing.iter().any(|e| e.start_date == day && e.name == name);
        if !already {
            let _ = events_repo.create_event(&name, "occasion", "suggested", &day, &day);
        }
        created.push(SuggestedEvent {
            name,
            start_date: day.clone(),
            end_date: day,
            item_count: group.len(),
        });
    }
    created
}