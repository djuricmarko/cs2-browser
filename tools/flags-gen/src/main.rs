//! Rasterizes the 4x3 SVGs of `flag-icons` (MIT, <https://github.com/lipis/flag-icons>)
//! into one texture atlas used by `src/ui/flags.rs`.
//!
//! Usage: `flags-gen path/to/flag-icons/flags/4x3 assets/flags`
//!
//! Writes `atlas.png` and `codes.txt` (uppercase ISO codes, one per line, in atlas order).
//! Each flag is `CELL_W`×`CELL_H` pixels inside a `PITCH_W`×`PITCH_H` slot whose 1 px
//! transparent border keeps linear filtering from bleeding into the neighbours.
//! Keep these numbers in sync with `src/ui/flags.rs`.

use resvg::{tiny_skia, usvg};

const CELL_W: u32 = 32;
const CELL_H: u32 = 24;
const PITCH_W: u32 = CELL_W + 2;
const PITCH_H: u32 = CELL_H + 2;
const COLUMNS: u32 = 16;

fn main() {
    if let Err(e) = run() {
        eprintln!("flags-gen: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [src, out] = args.as_slice() else {
        return Err("usage: flags-gen FLAGS_4X3_DIR OUT_DIR".into());
    };

    // Two-letter country flags only (skips regional ones like gb-eng and arc, eu, un...).
    let mut codes: Vec<String> = std::fs::read_dir(src)
        .map_err(|e| format!("{src}: {e}"))?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".svg").map(str::to_owned))
        .filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_lowercase()))
        .collect();
    codes.sort();
    if codes.is_empty() {
        return Err(format!("no flag SVGs in {src}"));
    }

    let rows = (codes.len() as u32).div_ceil(COLUMNS);
    let mut atlas =
        tiny_skia::Pixmap::new(COLUMNS * PITCH_W, rows * PITCH_H).ok_or("atlas size")?;
    let opts = usvg::Options::default();
    let resolvers = usvg::Resolvers::default();
    for (i, code) in codes.iter().enumerate() {
        let path = format!("{src}/{code}.svg");
        let data = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
        let tree =
            usvg::Tree::from_data(&data, &opts, &resolvers).map_err(|e| format!("{path}: {e}"))?;
        let size = tree.size();
        let (col, row) = (i as u32 % COLUMNS, i as u32 / COLUMNS);
        let transform = tiny_skia::Transform::from_scale(
            CELL_W as f32 / size.width(),
            CELL_H as f32 / size.height(),
        )
        .post_translate((col * PITCH_W + 1) as f32, (row * PITCH_H + 1) as f32);
        let mut flag = tiny_skia::Pixmap::new(atlas.width(), atlas.height()).ok_or("pixmap")?;
        resvg::render(&tree, transform, &mut flag.as_mut());
        // Clip to the cell: some SVGs draw past their viewBox.
        let clip = tiny_skia::IntRect::from_xywh(
            (col * PITCH_W + 1) as i32,
            (row * PITCH_H + 1) as i32,
            CELL_W,
            CELL_H,
        )
        .ok_or("cell rect")?;
        let cell = flag.clone_rect(clip).ok_or("clone cell")?;
        atlas.draw_pixmap(
            clip.x(),
            clip.y(),
            cell.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }

    let png = format!("{out}/atlas.png");
    atlas.save_png(&png).map_err(|e| format!("{png}: {e}"))?;
    let list = format!("{out}/codes.txt");
    let text: String = codes.iter().map(|c| c.to_uppercase() + "\n").collect();
    std::fs::write(&list, text).map_err(|e| format!("{list}: {e}"))?;
    eprintln!(
        "{} flags -> {}x{} atlas",
        codes.len(),
        atlas.width(),
        atlas.height()
    );
    Ok(())
}
