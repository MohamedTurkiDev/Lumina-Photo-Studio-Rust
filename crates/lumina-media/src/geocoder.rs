struct CityEntry {
    name: &'static str,
    lat: f64,
    lon: f64,
}

const CITIES: &[CityEntry] = &[
    // Tunisia
    CityEntry { name: "Tunis, Tunisia", lat: 36.8065, lon: 10.1815 },
    CityEntry { name: "Ariana, Tunisia", lat: 36.8625, lon: 10.1956 },
    CityEntry { name: "Ben Arous, Tunisia", lat: 36.7531, lon: 10.2189 },
    CityEntry { name: "La Marsa, Tunisia", lat: 36.8782, lon: 10.3247 },
    CityEntry { name: "Carthage, Tunisia", lat: 36.8528, lon: 10.3233 },
    CityEntry { name: "Bizerte, Tunisia", lat: 37.2744, lon: 9.8739 },
    CityEntry { name: "Nabeul, Tunisia", lat: 36.4561, lon: 10.7376 },
    CityEntry { name: "Hammamet, Tunisia", lat: 36.4000, lon: 10.6167 },
    CityEntry { name: "Kelibia, Tunisia", lat: 36.8476, lon: 11.0939 },
    CityEntry { name: "Zaghouan, Tunisia", lat: 36.4029, lon: 10.1429 },
    CityEntry { name: "Sousse, Tunisia", lat: 35.8256, lon: 10.6369 },
    CityEntry { name: "Monastir, Tunisia", lat: 35.7643, lon: 10.8113 },
    CityEntry { name: "Mahdia, Tunisia", lat: 35.5047, lon: 11.0622 },
    CityEntry { name: "Kairouan, Tunisia", lat: 35.6781, lon: 10.0963 },
    CityEntry { name: "Sfax, Tunisia", lat: 34.7406, lon: 10.7603 },
    CityEntry { name: "Gabes, Tunisia", lat: 33.8815, lon: 10.0982 },
    CityEntry { name: "Djerba, Tunisia", lat: 33.8076, lon: 10.8451 },
    CityEntry { name: "Zarzis, Tunisia", lat: 33.5040, lon: 11.1122 },
    CityEntry { name: "Medenine, Tunisia", lat: 33.3549, lon: 10.5055 },
    CityEntry { name: "Tataouine, Tunisia", lat: 32.9297, lon: 10.4518 },
    CityEntry { name: "Tozeur, Tunisia", lat: 33.9197, lon: 8.1335 },
    CityEntry { name: "Douz, Tunisia", lat: 33.4663, lon: 9.0203 },
    CityEntry { name: "Gafsa, Tunisia", lat: 34.4250, lon: 8.7842 },
    CityEntry { name: "Kasserine, Tunisia", lat: 35.1676, lon: 8.8365 },
    CityEntry { name: "Beja, Tunisia", lat: 36.7256, lon: 9.1817 },
    CityEntry { name: "Tabarka, Tunisia", lat: 36.9544, lon: 8.7580 },
    CityEntry { name: "Jendouba, Tunisia", lat: 36.5011, lon: 8.7802 },
    CityEntry { name: "Le Kef, Tunisia", lat: 36.1742, lon: 8.7049 },
    CityEntry { name: "Siliana, Tunisia", lat: 36.0850, lon: 9.3708 },
    CityEntry { name: "Sidi Bouzid, Tunisia", lat: 35.0382, lon: 9.4849 },
    // North Africa & Middle East
    CityEntry { name: "Algiers, Algeria", lat: 36.7538, lon: 3.0588 },
    CityEntry { name: "Oran, Algeria", lat: 35.6969, lon: -0.6331 },
    CityEntry { name: "Constantine, Algeria", lat: 36.3650, lon: 6.6147 },
    CityEntry { name: "Casablanca, Morocco", lat: 33.5731, lon: -7.5898 },
    CityEntry { name: "Marrakech, Morocco", lat: 31.6295, lon: -7.9811 },
    CityEntry { name: "Rabat, Morocco", lat: 34.0209, lon: -6.8416 },
    CityEntry { name: "Tripoli, Libya", lat: 32.8872, lon: 13.1913 },
    CityEntry { name: "Cairo, Egypt", lat: 30.0444, lon: 31.2357 },
    CityEntry { name: "Alexandria, Egypt", lat: 31.2001, lon: 29.9187 },
    CityEntry { name: "Dubai, UAE", lat: 25.2048, lon: 55.2708 },
    CityEntry { name: "Abu Dhabi, UAE", lat: 24.4539, lon: 54.3773 },
    CityEntry { name: "Doha, Qatar", lat: 25.2854, lon: 51.5310 },
    CityEntry { name: "Riyadh, Saudi Arabia", lat: 24.7136, lon: 46.6753 },
    CityEntry { name: "Jeddah, Saudi Arabia", lat: 21.4858, lon: 39.1925 },
    CityEntry { name: "Mecca, Saudi Arabia", lat: 21.3891, lon: 39.8579 },
    CityEntry { name: "Medina, Saudi Arabia", lat: 24.5247, lon: 39.5692 },
    CityEntry { name: "Istanbul, Turkey", lat: 41.0082, lon: 28.9784 },
    CityEntry { name: "Antalya, Turkey", lat: 36.8969, lon: 30.7133 },
    // Europe
    CityEntry { name: "Paris, France", lat: 48.8566, lon: 2.3522 },
    CityEntry { name: "Lyon, France", lat: 45.7640, lon: 4.8357 },
    CityEntry { name: "Marseille, France", lat: 43.2965, lon: 5.3698 },
    CityEntry { name: "Nice, France", lat: 43.7102, lon: 7.2620 },
    CityEntry { name: "Toulouse, France", lat: 43.6047, lon: 1.4442 },
    CityEntry { name: "Bordeaux, France", lat: 44.8378, lon: -0.5792 },
    CityEntry { name: "Lille, France", lat: 50.6292, lon: 3.0573 },
    CityEntry { name: "Strasbourg, France", lat: 48.5734, lon: 7.7521 },
    CityEntry { name: "London, UK", lat: 51.5074, lon: -0.1278 },
    CityEntry { name: "Manchester, UK", lat: 53.4808, lon: -2.2426 },
    CityEntry { name: "Berlin, Germany", lat: 52.5200, lon: 13.4050 },
    CityEntry { name: "Munich, Germany", lat: 48.1351, lon: 11.5820 },
    CityEntry { name: "Frankfurt, Germany", lat: 50.1109, lon: 8.6821 },
    CityEntry { name: "Rome, Italy", lat: 41.9028, lon: 12.4964 },
    CityEntry { name: "Milan, Italy", lat: 45.4642, lon: 9.1900 },
    CityEntry { name: "Palermo, Italy", lat: 38.1157, lon: 13.3615 },
    CityEntry { name: "Naples, Italy", lat: 40.8518, lon: 14.2681 },
    CityEntry { name: "Venice, Italy", lat: 45.4408, lon: 12.3155 },
    CityEntry { name: "Madrid, Spain", lat: 40.4168, lon: -3.7038 },
    CityEntry { name: "Barcelona, Spain", lat: 41.3874, lon: 2.1686 },
    CityEntry { name: "Lisbon, Portugal", lat: 38.7223, lon: -9.1393 },
    CityEntry { name: "Brussels, Belgium", lat: 50.8503, lon: 4.3517 },
    CityEntry { name: "Amsterdam, Netherlands", lat: 52.3676, lon: 4.9041 },
    CityEntry { name: "Geneva, Switzerland", lat: 46.2044, lon: 6.1432 },
    CityEntry { name: "Zurich, Switzerland", lat: 47.3769, lon: 8.5417 },
    CityEntry { name: "Vienna, Austria", lat: 48.2082, lon: 16.3738 },
    CityEntry { name: "Prague, Czechia", lat: 50.0755, lon: 14.4378 },
    CityEntry { name: "Athens, Greece", lat: 37.9838, lon: 23.7275 },
    CityEntry { name: "Stockholm, Sweden", lat: 59.3293, lon: 18.0686 },
    // Americas & Asia-Pacific
    CityEntry { name: "Montreal, Canada", lat: 45.5017, lon: -73.5673 },
    CityEntry { name: "Toronto, Canada", lat: 43.6532, lon: -79.3832 },
    CityEntry { name: "New York, USA", lat: 40.7128, lon: -74.0060 },
    CityEntry { name: "Los Angeles, USA", lat: 34.0522, lon: -118.2437 },
    CityEntry { name: "San Francisco, USA", lat: 37.7749, lon: -122.4194 },
    CityEntry { name: "Chicago, USA", lat: 41.8781, lon: -87.6298 },
    CityEntry { name: "Miami, USA", lat: 25.7617, lon: -80.1918 },
    CityEntry { name: "Tokyo, Japan", lat: 35.6762, lon: 139.6503 },
    CityEntry { name: "Seoul, South Korea", lat: 37.5665, lon: 126.9780 },
    CityEntry { name: "Singapore", lat: 1.3521, lon: 103.8198 },
    CityEntry { name: "Bangkok, Thailand", lat: 13.7563, lon: 100.5018 },
    CityEntry { name: "Sydney, Australia", lat: -33.8688, lon: 151.2093 },
];

fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0_f64;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat * 0.5).sin().powi(2) + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon * 0.5).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

pub fn reverse_geocode_offline(lat: f64, lon: f64) -> String {
    let mut best: Option<(&'static str, f64)> = None;
    for c in CITIES {
        let d = haversine_km(lat, lon, c.lat, c.lon);
        if best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((c.name, d));
        }
    }
    if let Some((name, km)) = best {
        if km <= 90.0 {
            return name.to_string();
        }
    }
    let ns = if lat >= 0.0 { "N" } else { "S" };
    let ew = if lon >= 0.0 { "E" } else { "W" };
    format!("{:.2}{ns}, {:.2}{ew}", lat.abs(), lon.abs())
}
