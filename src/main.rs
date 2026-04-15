mod exif_util;
mod location;

use clap::Parser;
use std::path::{Path, PathBuf};

/// Program to add GPS Exif tags to JPEGs based on Google Location History
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Path to the Google Location History JSON file (e.g., Records.json)
    #[arg(short, long)]
    json: PathBuf,

    /// Path to the target JPEG file or directory
    #[arg(short, long)]
    image: PathBuf,

    /// Maximum time difference in seconds strictly to assign location (default: 3600 seconds)
    #[arg(short, long, default_value_t = 3600)]
    max_diff: i64,

    /// Camera timezone offset in hours from UTC (e.g., 9 for JST)
    #[arg(short, long, default_value_t = 9)]
    timezone: i32,
}

fn process_image(
    path: &Path,
    records: &[location::LocationRecord],
    max_diff: i64,
    tz: i32,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Processing: {}", path.display());

    if let Some(dt) = exif_util::read_datetime_original(path, tz)? {
        println!("  Extracted Date: {} UTC", dt);

        if let Some((lat, lng)) = location::find_closest_location(records, dt, max_diff) {
            println!("  Found closest location: lat={}, lng={}", lat, lng);
            if let Err(e) = exif_util::write_gps_tags(path, lat, lng) {
                println!("  Failed to write GPS tags: {}", e);
            } else {
                println!("  Successfully wrote GPS tags.");
            }
        } else {
            println!("  Warning: No location found within {} seconds.", max_diff);
        }
    } else {
        println!("  Warning: No DateTimeOriginal EXIF tag found.");
    }

    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    println!("Loading Location History from: {}", args.json.display());
    // Use string path fallback if to_str fails (which shouldn't happen usually)
    let json_path = args.json.to_string_lossy().into_owned();
    let records = match location::load_locations(&json_path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Failed to load locations: {}", e);
            return Ok(());
        }
    };
    println!("Loaded {} location records.", records.len());

    if args.image.is_dir() {
        for entry in walkdir::WalkDir::new(&args.image).into_iter().filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension() {
                    let ext_str = ext.to_string_lossy().to_lowercase();
                    if ext_str == "jpg" || ext_str == "jpeg" {
                        if let Err(e) = process_image(path, &records, args.max_diff, args.timezone) {
                            eprintln!("Error processing {}: {}", path.display(), e);
                        }
                    }
                }
            }
        }
    } else {
        if let Err(e) = process_image(&args.image, &records, args.max_diff, args.timezone) {
            eprintln!("Error processing {}: {}", args.image.display(), e);
        }
    }

    println!("Done.");
    Ok(())
}
