//! Read normalized PNG and OCR pairs locally. No capture, input or database.
use autosw::screen::vision::{Frame, H, W};
use std::{fs, io::BufReader, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("请提供 captures 下的会话目录")?,
    );
    let mut frames = fs::read_dir(dir)?
        .filter_map(|f| f.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|s| s == "png"))
        .collect::<Vec<_>>();
    frames.sort();
    if frames.is_empty() {
        return Err("未找到调试截图".into());
    }
    for path in frames {
        let mut reader = png::Decoder::new(BufReader::new(fs::File::open(&path)?)).read_info()?;
        let mut rgb = vec![0; W * H * 3];
        let info = reader.next_frame(&mut rgb)?;
        if info.width != W as u32
            || info.height != H as u32
            || info.color_type != png::ColorType::Rgb
            || info.bit_depth != png::BitDepth::Eight
        {
            return Err("需要 AutoSW 输出的标准化截图".into());
        }
        let words = serde_json::from_slice(&fs::read(path.with_extension("json"))?)?;
        let frame = Frame { rgb, words };
        println!("{}  {}", path.display(), frame.review_status());
    }
    Ok(())
}
