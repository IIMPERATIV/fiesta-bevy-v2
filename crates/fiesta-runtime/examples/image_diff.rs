//! Deterministic image difference for fixed-camera capture pairs.
//!
//! Writes the summary text and an amplified difference image. Used by the
//! particle-age capture evidence; the material-colour example has its own
//! built-in version.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut a = None;
    let mut b = None;
    let mut out = PathBuf::from("screenshots/image-diff.txt");
    let mut label = "image diff".to_string();
    let mut bands = 1u32;
    let mut labels: Vec<String> = Vec::new();
    let mut min_delta = 2u8;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--a" => a = args.next().map(PathBuf::from),
            "--b" => b = args.next().map(PathBuf::from),
            "--out" => {
                if let Some(value) = args.next() {
                    out = PathBuf::from(value);
                }
            }
            "--label" => {
                if let Some(value) = args.next() {
                    label = value;
                }
            }
            "--bands" => {
                bands = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .filter(|value| *value > 0)
                    .unwrap_or(1);
            }
            "--labels" => {
                if let Some(value) = args.next() {
                    labels = value.split(',').map(str::to_owned).collect();
                }
            }
            "--min-delta" => {
                min_delta = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(min_delta);
            }
            other => eprintln!("unknown argument: {other}"),
        }
    }
    let (Some(a), Some(b)) = (a, b) else {
        eprintln!("--a and --b are required");
        return ExitCode::from(2);
    };
    match compare(&a, &b, &out, &label, bands, &labels, min_delta) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn compare(
    a_path: &PathBuf,
    b_path: &PathBuf,
    out: &PathBuf,
    label: &str,
    bands: u32,
    labels: &[String],
    min_delta: u8,
) -> Result<String, String> {
    let a = image::open(a_path)
        .map_err(|error| format!("read {}: {error}", a_path.display()))?
        .to_rgba8();
    let b = image::open(b_path)
        .map_err(|error| format!("read {}: {error}", b_path.display()))?
        .to_rgba8();
    if a.dimensions() != b.dimensions() {
        return Err(format!(
            "size mismatch: {}x{} vs {}x{}",
            a.width(),
            a.height(),
            b.width(),
            b.height()
        ));
    }

    let width = a.width();
    let height = a.height();
    let mut changed = 0u64;
    let mut sum_abs = 0u64;
    let mut max_abs = 0u8;
    let mut bbox = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut band_changed = vec![0u64; bands as usize];
    let mut band_sum_abs = vec![0u64; bands as usize];
    let mut band_max_abs = vec![0u8; bands as usize];
    let mut diff_image = image::RgbaImage::new(width, height);
    for (x, y, pixel_a) in a.enumerate_pixels() {
        let pixel_b = b.get_pixel(x, y);
        let band = ((y as u64 * bands as u64) / height.max(1) as u64) as usize;
        let band = band.min(bands as usize - 1);
        let mut pixel_diff = image::Rgba([0, 0, 0, 255]);
        let mut pixel_changed = false;
        for channel in 0..3 {
            let delta = pixel_a[channel].abs_diff(pixel_b[channel]);
            sum_abs += delta as u64;
            band_sum_abs[band] += delta as u64;
            max_abs = max_abs.max(delta);
            band_max_abs[band] = band_max_abs[band].max(delta);
            if delta >= min_delta && delta > 0 {
                pixel_changed = true;
            }
            pixel_diff[channel] = (delta as u16 * 8).min(255) as u8;
        }
        if pixel_changed {
            changed += 1;
            band_changed[band] += 1;
            bbox.0 = bbox.0.min(x);
            bbox.1 = bbox.1.min(y);
            bbox.2 = bbox.2.max(x);
            bbox.3 = bbox.3.max(y);
        }
        diff_image.put_pixel(x, y, pixel_diff);
    }
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    let diff_image_path = out.with_extension("png");
    diff_image
        .save(&diff_image_path)
        .map_err(|error| format!("save {}: {error}", diff_image_path.display()))?;

    let pixels = (width as u64) * (height as u64);
    let changed_percent = if pixels == 0 {
        0.0
    } else {
        changed as f64 * 100.0 / pixels as f64
    };
    let mean_abs = if pixels == 0 {
        0.0
    } else {
        sum_abs as f64 / (pixels as f64 * 3.0)
    };
    let bbox_text = if changed == 0 {
        "none".to_string()
    } else {
        format!("{},{}-{},{}", bbox.0, bbox.1, bbox.2, bbox.3)
    };
    let mut band_text = String::new();
    for band in 0..bands as usize {
        let first_row = band as u32 * height / bands;
        let end_row = (band as u32 + 1) * height / bands;
        let band_pixels = width as u64 * (end_row - first_row) as u64;
        let band_changed_percent = if band_pixels == 0 {
            0.0
        } else {
            band_changed[band] as f64 * 100.0 / band_pixels as f64
        };
        let band_mean = if band_pixels == 0 {
            0.0
        } else {
            band_sum_abs[band] as f64 / (band_pixels as f64 * 3.0)
        };
        let name = labels
            .get(band)
            .map(String::as_str)
            .unwrap_or("unlabelled");
        band_text.push_str(&format!(
            "band_{band} ({name}): changed={} ({band_changed_percent:.4}%) \
             mean_abs_rgb={band_mean:.6} max_abs_rgb={}\n",
            band_changed[band], band_max_abs[band]
        ));
    }
    let summary = format!(
        "{label}\n\
         image_a: {}\n\
         image_b: {}\n\
         diff_image: {}\n\
         size: {width}x{height}\n\
         enabled: diff_bands={bands} min_delta={min_delta}\n\
         changed_pixels: {changed} ({changed_percent:.4}%)\n\
         mean_abs_rgb: {mean_abs:.6}\n\
         max_abs_rgb: {max_abs}\n\
         bbox: {bbox_text}\n\
         {band_text}",
        a_path.display(),
        b_path.display(),
        diff_image_path.display()
    );
    std::fs::write(out, &summary)
        .map_err(|error| format!("write {}: {error}", out.display()))?;
    Ok(summary)
}
