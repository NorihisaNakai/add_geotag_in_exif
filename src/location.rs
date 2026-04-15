use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufReader;

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LocationRecord {
    pub latitude_e7: Option<f64>,
    pub longitude_e7: Option<f64>,
    pub timestamp: Option<String>,
    #[serde(rename = "timestampMs")]
    pub timestamp_ms: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SemanticSegment {
    #[serde(rename = "startTime")]
    pub start_time: Option<String>,
    #[serde(rename = "endTime")]
    pub end_time: Option<String>,
    #[serde(rename = "timelinePath")]
    pub timeline_path: Option<Vec<TimelinePoint>>,
    pub visit: Option<Visit>,
}

#[derive(Debug, Deserialize)]
struct Visit {
    #[serde(rename = "topCandidate")]
    pub top_candidate: Option<TopCandidate>,
}

#[derive(Debug, Deserialize)]
struct TopCandidate {
    #[serde(rename = "placeLocation")]
    pub place_location: Option<PlaceLocation>,
}

#[derive(Debug, Deserialize)]
struct PlaceLocation {
    #[serde(rename = "latLng")]
    pub lat_lng: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TimelinePoint {
    pub point: String,
    pub time: String,
}

#[derive(Debug, Deserialize)]
struct AnyHistory {
    pub locations: Option<Vec<LocationRecord>>,
    #[serde(rename = "semanticSegments")]
    pub semantic_segments: Option<Vec<SemanticSegment>>,
}

impl LocationRecord {
    pub fn get_timestamp(&self) -> Option<DateTime<Utc>> {
        // Try parsing ISO8601 string first (Recent format)
        if let Some(ref ts) = self.timestamp {
            if let Ok(dt) = ts.parse::<DateTime<Utc>>() {
                return Some(dt);
            }
        }
        // Fallback to timestampMs (Older format)
        if let Some(ref ts_ms) = self.timestamp_ms {
            if let Ok(ms) = ts_ms.parse::<i64>() {
                if let Some(dt) = Utc.timestamp_millis_opt(ms).single() {
                    return Some(dt);
                }
            }
        }
        None
    }

    pub fn get_lat_lng(&self) -> Option<(f64, f64)> {
        match (self.latitude_e7, self.longitude_e7) {
            (Some(lat), Some(lng)) => Some((lat / 1e7, lng / 1e7)),
            _ => None,
        }
    }
}

pub fn load_locations(path: &str) -> Result<Vec<LocationRecord>, Box<dyn std::error::Error>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let history: AnyHistory = serde_json::from_reader(reader)?;

    // 以前の Records.json フォーマット
    if let Some(locations) = history.locations {
        return Ok(locations);
    }

    // 新しい Semantic Location History フォーマット
    if let Some(segments) = history.semantic_segments {
        let mut locations = Vec::new();

        let parse_lat_lng = |point_str: &str| -> Option<(f64, f64)> {
            let parts: Vec<&str> = point_str.split(',').collect();
            if parts.len() == 2 {
                let lat_str = parts[0].trim().trim_end_matches('°');
                let lng_str = parts[1].trim().trim_end_matches('°');
                if let (Ok(lat), Ok(lng)) = (lat_str.parse::<f64>(), lng_str.parse::<f64>()) {
                    return Some((lat, lng));
                }
            }
            None
        };

        for seg in segments {
            // タイムラインの通過地点を追加
            if let Some(path) = seg.timeline_path {
                for pt in path {
                    if let Some((lat, lng)) = parse_lat_lng(&pt.point) {
                        locations.push(LocationRecord {
                            latitude_e7: Some(lat * 1e7),
                            longitude_e7: Some(lng * 1e7),
                            timestamp: Some(pt.time.clone()),
                            timestamp_ms: None,
                        });
                    }
                }
            }

            // 滞在箇所(Visit)の開始・終了時間を追加
            // （タイムラインの点が存在しない滞在時間中の点として機能させるため）
            if let Some(visit) = seg.visit {
                if let Some(tc) = visit.top_candidate {
                    if let Some(pl) = tc.place_location {
                        if let Some(lat_lng_str) = pl.lat_lng {
                            if let Some((lat, lng)) = parse_lat_lng(&lat_lng_str) {
                                if let Some(st) = &seg.start_time {
                                    locations.push(LocationRecord {
                                        latitude_e7: Some(lat * 1e7),
                                        longitude_e7: Some(lng * 1e7),
                                        timestamp: Some(st.clone()),
                                        timestamp_ms: None,
                                    });
                                }
                                if let Some(et) = &seg.end_time {
                                    locations.push(LocationRecord {
                                        latitude_e7: Some(lat * 1e7),
                                        longitude_e7: Some(lng * 1e7),
                                        timestamp: Some(et.clone()),
                                        timestamp_ms: None,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        return Ok(locations);
    }

    Err("JSON format not recognized (missing `locations` or `semanticSegments`)".into())
}

pub fn find_closest_location(
    records: &[LocationRecord],
    target_time: DateTime<Utc>,
    max_diff_seconds: i64,
) -> Option<(f64, f64)> {
    let mut closest = None;
    let mut min_diff = max_diff_seconds;

    for record in records {
        if let Some(record_time) = record.get_timestamp() {
            let diff = (record_time.timestamp() - target_time.timestamp()).abs();
            if diff <= min_diff {
                min_diff = diff;
                if let Some((lat, lng)) = record.get_lat_lng() {
                    closest = Some((lat, lng));
                }
            }
        }
    }
    closest
}
