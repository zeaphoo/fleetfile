use std::time::Instant;

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/home/ubuntu/图片".into());
    let size: u32 = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(128);
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            matches!(
                p.extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
                "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "tiff" | "ico"
            )
        })
        .collect();
    files.sort();
    let t_all = Instant::now();
    let (mut total_bytes, mut worst, mut worst_name) = (0usize, 0f64, String::new());
    for f in &files {
        let t = Instant::now();
        match fleetfile_core::make_thumbnail(f.to_str().unwrap(), size) {
            Ok(b) => {
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                if ms > worst {
                    worst = ms;
                    worst_name = f.file_name().unwrap().to_string_lossy().into_owned();
                }
                total_bytes += b.len();
            }
            Err(e) => println!("ERR {}: {e}", f.display()),
        }
    }
    let ms = t_all.elapsed().as_secs_f64() * 1000.0;
    println!(
        "{} images, size={} -> total {:.1} ms ({:.2} ms/img), payload {:.1} KB ({:.1} KB/img), worst {:.0} ms ({})",
        files.len(),
        size,
        ms,
        ms / files.len() as f64,
        total_bytes as f64 / 1024.0,
        total_bytes as f64 / 1024.0 / files.len() as f64,
        worst,
        worst_name
    );
}
