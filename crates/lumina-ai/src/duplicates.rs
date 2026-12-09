use lumina_db::MediaItem;
use lumina_media::hamming_distance;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub kind: &'static str, // "exact" | "similar"
    pub items: Vec<MediaItem>,
}

pub fn sort_best_first(items: &mut [MediaItem]) {
    items.sort_by(|a, b| {
        let qa = a.quality_score;
        let qb = b.quality_score;
        qb.partial_cmp(&qa)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.file_size.cmp(&a.file_size))
            .then_with(|| a.id.cmp(&b.id))
    });
}

pub fn find_exact_duplicates(items: &[MediaItem]) -> Vec<DuplicateGroup> {
    let mut by_sha: HashMap<&str, Vec<MediaItem>> = HashMap::new();
    for it in items {
        if !it.sha256.is_empty() {
            by_sha.entry(&it.sha256).or_default().push(it.clone());
        }
    }
    let mut groups: Vec<DuplicateGroup> = by_sha
        .into_values()
        .filter(|g| g.len() > 1)
        .map(|mut g| {
            sort_best_first(&mut g);
            DuplicateGroup { kind: "exact", items: g }
        })
        .collect();
    groups.sort_by(|a, b| b.items.len().cmp(&a.items.len()));
    groups
}

pub fn find_similar_photos(items: &[MediaItem], max_hamming: u32) -> Vec<DuplicateGroup> {
    let hashed: Vec<&MediaItem> = items
        .iter()
        .filter(|m| m.media_type == "photo" && m.phash.as_deref().map(|s| !s.is_empty()).unwrap_or(false))
        .collect();

    let mut visited = vec![false; hashed.len()];
    let mut groups = Vec::new();

    for i in 0..hashed.len() {
        if visited[i] {
            continue;
        }
        let h_i = hashed[i].phash.as_deref().unwrap_or("");
        let mut cluster = vec![hashed[i].clone()];
        visited[i] = true;

        for j in (i + 1)..hashed.len() {
            if visited[j] {
                continue;
            }
            let h_j = hashed[j].phash.as_deref().unwrap_or("");
            if hamming_distance(h_i, h_j).map(|d| d <= max_hamming).unwrap_or(false) {
                visited[j] = true;
                cluster.push(hashed[j].clone());
            }
        }
        if cluster.len() > 1 {
            sort_best_first(&mut cluster);
            groups.push(DuplicateGroup { kind: "similar", items: cluster });
        }
    }
    groups
}