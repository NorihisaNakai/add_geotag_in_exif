use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone, Utc};

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub fn read_datetime_original(
    path: &Path,
    timezone_offset_hours: i32,
) -> Result<Option<DateTime<Utc>>, Box<dyn std::error::Error>> {
    let file = File::open(path)?;
    let mut bufreader = BufReader::new(&file);
    let exifreader = exif::Reader::new();
    let exif_data = exifreader.read_from_container(&mut bufreader)?;

    if let Some(field) = exif_data.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY) {
        if let exif::Value::Ascii(ref vec) = field.value {
            if let Some(date_slice) = vec.first() {
                let date_str = std::str::from_utf8(date_slice)?;
                // Typically "YYYY:MM:DD HH:MM:SS"
                if let Ok(naive) = NaiveDateTime::parse_from_str(date_str, "%Y:%m:%d %H:%M:%S") {
                    let offset = FixedOffset::east_opt(timezone_offset_hours * 3600)
                        .ok_or("Invalid timezone offset")?;
                    let dt = offset
                        .from_local_datetime(&naive)
                        .single()
                        .ok_or("Invalid local datetime")?;
                    return Ok(Some(dt.with_timezone(&Utc)));
                }
            }
        }
    }

    Ok(None)
}

use std::process::Command;

pub fn write_gps_tags(path: &Path, lat: f64, lng: f64) -> Result<(), Box<dyn std::error::Error>> {
    let lat_ref = if lat >= 0.0 { "N" } else { "S" };
    let lng_ref = if lng >= 0.0 { "E" } else { "W" };

    // Use exiftool to write GPS tags
    // e.g., exiftool -GPSLatitude=lat -GPSLatitudeRef=N -GPSLongitude=lng -GPSLongitudeRef=E file.jpg -overwrite_original
    let status = Command::new("exiftool")
        .arg(format!("-GPSLatitude={}", lat.abs()))
        .arg(format!("-GPSLatitudeRef={}", lat_ref))
        .arg(format!("-GPSLongitude={}", lng.abs()))
        .arg(format!("-GPSLongitudeRef={}", lng_ref))
        .arg("-overwrite_original")
        .arg(path)
        .status();

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("exiftool exited with status: {}", s).into()),
        Err(e) => Err(format!("Failed to execute exiftool. Is it installed? Error: {}", e).into()),
    }
}
