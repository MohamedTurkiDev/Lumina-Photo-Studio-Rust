use lumina_db::MediaItem;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct MemoryCard {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub media_ids: Vec<i64>,
    pub cover_media_id: Option<i64>,
}

pub fn generate_memories(items: &[MediaItem]) -> Vec<MemoryCard> {
    let mut cards = Vec::new();
    if items.is_empty() {
        return cards;
    }

    // 1. Favorite Moments
    let favs: Vec<i64> = items.iter().filter(|m| m.is_favorite).map(|m| m.id).collect();
    if !favs.is_empty() {
        cards.push(MemoryCard {
            key: "favorites_collection".into(),
            title: "Favorite Moments".into(),
            subtitle: format!("{} starred items", favs.len()),
            cover_media_id: favs.first().copied(),
            media_ids: favs,
        });
    }

    // 2. Recent Highlights (top 20 highest-quality recent photos)
    let mut recent: Vec<&MediaItem> = items.iter().filter(|m| m.media_type == "photo").take(60).collect();
    recent.sort_by(|a, b| b.quality_score.partial_cmp(&a.quality_score).unwrap_or(std::cmp::Ordering::Equal));
    let recent_ids: Vec<i64> = recent.into_iter().take(20).map(|m| m.id).collect();
    if recent_ids.len() >= 3 {
        cards.push(MemoryCard {
            key: "recent_highlights".into(),
            title: "Recent Highlights".into(),
            subtitle: format!("{} sharpest recent photos", recent_ids.len()),
            cover_media_id: recent_ids.first().copied(),
            media_ids: recent_ids,
        });
    }

    // 3. Best of <Year>
    let mut by_year: BTreeMap<String, Vec<&MediaItem>> = BTreeMap::new();
    for it in items {
        if let Some(y) = it.date_taken.get(..4) {
            if y.chars().all(|c| c.is_ascii_digit()) {
                by_year.entry(y.to_string()).or_default().push(it);
            }
        }
    }
    for (year, mut group) in by_year.into_iter().rev() {
        if group.len() < 3 {
            continue;
        }
        group.sort_by(|a, b| b.quality_score.partial_cmp(&a.quality_score).unwrap_or(std::cmp::Ordering::Equal));
        let ids: Vec<i64> = group.into_iter().take(30).map(|m| m.id).collect();
        cards.push(MemoryCard {
            key: format!("best_of_{year}"),
            title: format!("Best of {year}"),
            subtitle: format!("{} curated memories", ids.len()),
            cover_media_id: ids.first().copied(),
            media_ids: ids,
        });
    }
    cards
}