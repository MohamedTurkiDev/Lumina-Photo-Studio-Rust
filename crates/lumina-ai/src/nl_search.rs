#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SearchCriteria {
    pub raw_query: String,
    pub keywords: Vec<String>,
    pub media_type: Option<String>,
    pub favorites_only: bool,
    pub year: Option<u32>,
    pub month: Option<u32>,
}

pub fn parse_natural_query(query: &str) -> SearchCriteria {
    let mut crit = SearchCriteria {
        raw_query: query.trim().to_string(),
        ..Default::default()
    };

    for tok in query.to_ascii_lowercase().split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_alphanumeric());
        if clean.is_empty() {
            continue;
        }
        match clean {
            "video" | "videos" | "movie" | "movies" | "clip" | "clips" => {
                crit.media_type = Some("video".into());
            }
            "photo" | "photos" | "picture" | "pictures" | "image" | "images" => {
                crit.media_type = Some("photo".into());
            }
            "favorite" | "favorites" | "fav" | "favs" | "liked" => {
                crit.favorites_only = true;
            }
            "january" | "jan" => crit.month = Some(1),
            "february" | "feb" => crit.month = Some(2),
            "march" | "mar" => crit.month = Some(3),
            "april" | "apr" => crit.month = Some(4),
            "may" => crit.month = Some(5),
            "june" | "jun" => crit.month = Some(6),
            "july" | "jul" => crit.month = Some(7),
            "august" | "aug" => crit.month = Some(8),
            "september" | "sep" | "sept" => crit.month = Some(9),
            "october" | "oct" => crit.month = Some(10),
            "november" | "nov" => crit.month = Some(11),
            "december" | "dec" => crit.month = Some(12),
            "from" | "in" | "of" | "with" | "the" | "my" | "all" => {}
            other => {
                if other.len() == 4 && other.chars().all(|c| c.is_ascii_digit()) {
                    if let Ok(y) = other.parse::<u32>() {
                        if (1970..=2100).contains(&y) {
                            crit.year = Some(y);
                            continue;
                        }
                    }
                }
                crit.keywords.push(other.to_string());
            }
        }
    }
    crit
}