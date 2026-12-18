//! Developer aid for checking the UI: with `TG_SNAPSHOT=<file.png>` the app
//! renders a few frames, saves a picture of its own window (only what the
//! app itself drew, never other windows) and quits. `TG_SNAPSHOT_TRACK=<0-7>`
//! selects a track first. Normal use never sets these variables.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui;

pub struct Snapshot {
    path: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
    pub track: Option<usize>,
    /// `TG_SNAPSHOT_PLAY=1`: start playback with the speakers muted.
    pub play: bool,
    /// `TG_SNAPSHOT_KNOB=<n>`: put the right-jog highlight on knob n.
    pub knob: Option<usize>,
    /// `TG_SNAPSHOT_MANUAL=<0-4>`: open the manual on that page.
    pub manual: Option<usize>,
    /// `TG_SNAPSHOT_LEARN=1`: show the "link a control" banner.
    pub learn: bool,
    /// `TG_SNAPSHOT_SIZE=<w>x<h>`: window size in points.
    size: Option<egui::Vec2>,
}

impl Snapshot {
    pub fn from_env() -> Option<Self> {
        let path = std::env::var_os("TG_SNAPSHOT").map(PathBuf::from)?;
        let track = std::env::var("TG_SNAPSHOT_TRACK").ok().and_then(|t| t.parse().ok());
        let play = std::env::var("TG_SNAPSHOT_PLAY").is_ok_and(|v| v == "1");
        let knob = std::env::var("TG_SNAPSHOT_KNOB").ok().and_then(|t| t.parse().ok());
        let manual = std::env::var("TG_SNAPSHOT_MANUAL").ok().and_then(|t| t.parse().ok());
        let learn = std::env::var("TG_SNAPSHOT_LEARN").is_ok_and(|v| v == "1");
        let size = std::env::var("TG_SNAPSHOT_SIZE").ok().and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some(egui::vec2(w.parse().ok()?, h.parse().ok()?))
        });
        Some(Self {
            path,
            frames: 0,
            requested: false,
            done: Arc::new(AtomicBool::new(false)),
            track,
            play,
            knob,
            manual,
            learn,
            size,
        })
    }

    /// Call once per frame.
    pub fn tick(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        if self.frames == 1
            && let Some(size) = self.size
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        if self.frames == 40 && !self.requested {
            self.requested = true;
            let path = self.path.clone();
            let done = self.done.clone();
            let repaint = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let [w, h] = img.resolution();
                let rgb: Vec<u8> = img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
                let _ = write_png(&path, w as u32, h as u32, &rgb);
                done.store(true, Ordering::Relaxed);
                repaint.request_repaint();
            })));
        }
        if self.done.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

/// Minimal PNG writer (RGB, uncompressed deflate blocks).
pub fn write_png(path: &Path, width: u32, height: u32, rgb: &[u8]) -> std::io::Result<()> {
    let row = width as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0); // filter: none
        raw.extend_from_slice(&rgb[y * row..(y + 1) * row]);
    }
    let mut z = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65_535).peekable();
    while let Some(block) = chunks.next() {
        z.push(u8::from(chunks.peek().is_none()));
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(z.len() + 64);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    std::fs::File::create(path)?.write_all(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn writes_a_png_header() {
        let path = std::env::temp_dir().join(format!("tg-snap-{}.png", std::process::id()));
        write_png(&path, 2, 2, &[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(&bytes[12..16], b"IHDR");
        assert!(bytes.ends_with(&[0xAE, 0x42, 0x60, 0x82]));
    }
}
