use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub date: u64,
}

impl Release {
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.notes.lines().map(|note| note.trim().trim_start_matches(['-', '*', '•']).trim()).filter(|note| !note.is_empty())
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Manifest {
    history: Vec<Release>,
}

pub fn parts(version: &str) -> [u32; 3] {
    let mut numbers = version.trim().trim_start_matches('v').split('.').map(|part| part.parse().unwrap_or(0));
    [numbers.next().unwrap_or(0), numbers.next().unwrap_or(0), numbers.next().unwrap_or(0)]
}

pub fn newer(a: &str, b: &str) -> bool {
    parts(a) > parts(b)
}

pub fn between(history: &[Release], from: &str, to: &str) -> Vec<Release> {
    history.iter().filter(|release| !release.notes.trim().is_empty() && newer(&release.version, from) && !newer(&release.version, to)).cloned().collect()
}

pub fn parse_history(json: &str) -> Vec<Release> {
    let mut releases = match serde_json::from_str::<serde_json::Value>(json) {
        Ok(serde_json::Value::Array(_)) => serde_json::from_str::<Vec<Release>>(json).unwrap_or_default(),
        Ok(serde_json::Value::Object(map)) if map.contains_key("history") => serde_json::from_str::<Manifest>(json).map(|manifest| manifest.history).unwrap_or_default(),
        Ok(serde_json::Value::Object(map)) => map.into_iter().map(|(version, notes)| Release { version, notes: notes.as_str().unwrap_or_default().to_string(), date: 0 }).collect(),
        _ => Vec::new(),
    };
    releases.retain(|release| !release.notes.trim().is_empty());
    releases.sort_by(|a, b| parts(&b.version).cmp(&parts(&a.version)));
    releases
}

pub fn display_note(note: &str) -> String {
    let note = note.trim().trim_start_matches(['-', '*', '•']).trim();
    let mut letters = note.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

pub fn format_date(unix: u64) -> String {
    if unix == 0 {
        return String::new();
    }
    let (year, month, day) = civil(unix);
    const NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {day}, {year}", NAMES[(month - 1) as usize])
}

fn civil(unix: u64) -> (i64, i64, i64) {
    let shifted = (unix / 86_400) as i64 + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("1.2.10", "1.2.9"));
        assert!(newer("v2.0.0", "1.9.9"));
        assert!(!newer("1.2.9", "1.2.9"));
    }

    #[test]
    fn history_reads_every_shape() {
        let list = parse_history(r#"[{"version":"1.0.1","notes":"a","date":1}, {"version":"1.0.2","notes":"b"}]"#);
        assert_eq!(list.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(), ["1.0.2", "1.0.1"]);
        let manifest = parse_history(r#"{"version":"1.0.2","history":[{"version":"1.0.2","notes":"b"}]}"#);
        assert_eq!(manifest.len(), 1);
        let map = parse_history(r#"{"1.0.3":"c\nd","1.0.10":"e"}"#);
        assert_eq!(map[0].version, "1.0.10");
        assert_eq!(map[1].lines().count(), 2);
    }

    #[test]
    fn dates_read_as_a_person_writes_them() {
        assert_eq!(format_date(1_795_804_200), "Nov 27, 2026");
        assert_eq!(format_date(0), "");
    }

    #[test]
    fn notes_get_a_capital_and_lose_their_bullet() {
        assert_eq!(display_note("- share button copies the song link "), "Share button copies the song link");
    }
}
