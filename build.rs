use std::env;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/app_icon.svg");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR must be set"));
    let ico_path = out_dir.join("musicaly.ico");

    if let Err(err) = generate_ico("assets/app_icon.svg", &ico_path) {
        println!("cargo:warning=Failed to generate musicaly.ico from SVG: {err}");
        return;
    }

    // Copy to a deterministic path for Inno Setup (SetupIconFile=..\target\musicaly.ico).
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into()));
    let target_dir = manifest_dir.join("target");
    let _ = fs::create_dir_all(&target_dir);
    let _ = fs::copy(&ico_path, target_dir.join("musicaly.ico"));

    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico_path.to_str().expect("Valid UTF-8 icon path"));
    res.set("ProductName", "musicaly");
    res.set("FileDescription", "musicaly — Offline Windows Music Player");
    res.set("OriginalFilename", "musicaly.exe");
    res.set("InternalName", "musicaly");
    res.set("CompanyName", "musicaly");
    res.set("FileVersion", env!("CARGO_PKG_VERSION"));
    res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
    res.set("LegalCopyright", "Copyright (c) 2026 musicaly");

    if let Err(err) = res.compile() {
        println!("cargo:warning=winresource compile failed: {err}");
    }
}

fn generate_ico(svg_path: &str, out_ico: &PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let svg_data = fs::read(svg_path)?;
    let opts = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(&svg_data, &opts)?;
    let src_size = tree.size();

    let sizes: [u32; 6] = [16, 32, 48, 64, 128, 256];
    let mut icon_dir = ico::IconDir::new(ico::ResourceType::Icon);

    for size in sizes {
        let mut pixmap = tiny_skia::Pixmap::new(size, size)
            .ok_or_else(|| format!("Failed to allocate {size}x{size} pixmap"))?;

        let scale_x = size as f32 / src_size.width();
        let scale_y = size as f32 / src_size.height();
        let transform = tiny_skia::Transform::from_scale(scale_x, scale_y);

        resvg::render(&tree, transform, &mut pixmap.as_mut());

        // tiny-skia produces premultiplied RGBA; convert to straight RGBA for ICO.
        let mut rgba = pixmap.take();
        for px in rgba.chunks_exact_mut(4) {
            let a = px[3];
            if a > 0 && a < 255 {
                let af = a as f32 / 255.0;
                px[0] = ((px[0] as f32 / af).round()).clamp(0.0, 255.0) as u8;
                px[1] = ((px[1] as f32 / af).round()).clamp(0.0, 255.0) as u8;
                px[2] = ((px[2] as f32 / af).round()).clamp(0.0, 255.0) as u8;
            }
        }

        let image = ico::IconImage::from_rgba_data(size, size, rgba);
        icon_dir.add_entry(ico::IconDirEntry::encode(&image)?);
    }

    let file = File::create(out_ico)?;
    let mut writer = BufWriter::new(file);
    icon_dir.write(&mut writer)?;
    Ok(())
}
