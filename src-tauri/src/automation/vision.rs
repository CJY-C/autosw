use crate::{storage::err, Result};
use base64::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::Cursor;

// Coordinates are in units of 1/1036 of client height. The inventory is
// right-aligned and the power-up modal is centred.
pub const H: usize = 1036;
pub const W: usize = 1554;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Word {
    pub x: i32,
    pub y: i32,
    pub text: String,
}
pub struct Frame {
    pub rgb: Vec<u8>,
    pub words: Vec<Word>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Page {
    Grid,
    Detail,
    Upgrade,
    Unknown,
}
impl Frame {
    pub fn normalized(
        pixels: &[u8],
        w: usize,
        h: usize,
        channels: usize,
        bgr: bool,
    ) -> Result<Self> {
        if !(3..=4).contains(&channels)
            || h < 680
            || w < 1020
            || w > 8192
            || h > 8192
            || pixels.len() != w * h * channels
            || (w as f64 / h as f64 - 1.5).abs() > 0.012
        {
            return Err("需要 3:2 游戏客户区，建议 1920×1280 或 1536×1024".into());
        }
        let mut rgb = Vec::with_capacity(W * H * 3);
        for y in 0..H {
            for x in 0..W {
                let i = ((y * h / H) * w + x * w / W) * channels;
                if bgr {
                    rgb.extend([pixels[i + 2], pixels[i + 1], pixels[i]])
                } else {
                    rgb.extend(&pixels[i..i + 3])
                }
            }
        }
        Ok(Self { rgb, words: vec![] })
    }
    pub fn png(&self, stride: usize) -> Result<Vec<u8>> {
        let mut data = vec![];
        let mut out = vec![];
        for row in self.rgb.chunks_exact(W * 3).step_by(stride) {
            for p in row.chunks_exact(3).step_by(stride) {
                data.extend_from_slice(p)
            }
        }
        let mut e = png::Encoder::new(
            Cursor::new(&mut out),
            W.div_ceil(stride) as u32,
            H.div_ceil(stride) as u32,
        );
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()
            .map_err(err)?
            .write_image_data(&data)
            .map_err(err)?;
        Ok(out)
    }
    pub fn preview(&self) -> Result<String> {
        Ok(format!(
            "data:image/png;base64,{}",
            BASE64_STANDARD.encode(self.png(2)?)
        ))
    }
    pub fn region(&self, l: i32, t: i32, r: i32, b: i32) -> String {
        let mut words: Vec<_> = self
            .words
            .iter()
            .filter(|w| w.x >= l && w.x < r && w.y >= t && w.y < b)
            .collect();
        words.sort_by_key(|w| w.x);
        words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<String>()
            .replace([' ', '　'], "")
            .replace('％', "%")
            .replace('＋', "+")
            .replace('，', ",")
            .replace('（', "(")
            .replace('）', ")")
    }
    pub fn pixel(&self, x: usize, y: usize) -> (u8, u8, u8) {
        let i = (y * W + x) * 3;
        (self.rgb[i], self.rgb[i + 1], self.rgb[i + 2])
    }
    pub fn gold(&self, x: usize, y: usize) -> bool {
        let (r, g, b) = self.pixel(x, y);
        r > 145 && g > 90 && (r as i32 - b as i32) > 48
    }
    pub fn page(&self) -> Page {
        if self.region(640, 112, 900, 194).contains("符文强化")
            && self.region(377, 656, 601, 718).contains("强化费用")
            && self.region(463, 736, 694, 815) == "强化"
            && self.region(673, 848, 879, 938) == "关闭"
        {
            return Page::Upgrade;
        }
        if self.region(981, 5, 1440, 75).contains("符文(")
            && self.region(1345, 267, 1548, 337) == "强化"
            && self.region(1345, 341, 1548, 416) == "出售"
            && self.gold(1367, 292)
            && self.gold(1505, 370)
        {
            return Page::Detail;
        }
        if self.region(985, 8, 1224, 78) == "符文管理"
            && self.region(953, 80, 1130, 133).contains("主属性")
            && self.region(953, 183, 1130, 239).contains("副属性")
            && self.gold(1088, 467)
        {
            return Page::Grid;
        }
        Page::Unknown
    }
}
