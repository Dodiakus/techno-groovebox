//! The window / taskbar icon, drawn in code: a little step grid.

use eframe::egui;

pub fn app_icon() -> egui::IconData {
    const SIZE: u32 = 64;
    const COLORS: [[u8; 3]; 4] = [[255, 120, 60], [255, 200, 80], [120, 220, 255], [200, 110, 255]];
    const ON: [[bool; 4]; 4] = [
        [true, false, true, false],
        [false, true, false, true],
        [true, true, true, true],
        [true, false, false, true],
    ];
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            if !inside_rounded(x, y, SIZE, 12) {
                continue;
            }
            let mut c = [21u8, 21, 28, 255];
            let (cx, cy) = (x as i32 - 6, y as i32 - 6);
            if (0..52).contains(&cx) && (0..52).contains(&cy) {
                let (col, row) = ((cx / 13) as usize, (cy / 13) as usize);
                let (ix, iy) = (cx % 13, cy % 13);
                if (1..12).contains(&ix) && (1..12).contains(&iy) {
                    c = if ON[row][col] {
                        let b = COLORS[row];
                        [b[0], b[1], b[2], 255]
                    } else {
                        [50, 50, 62, 255]
                    };
                }
            }
            let i = ((y * SIZE + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&c);
        }
    }
    egui::IconData { rgba, width: SIZE, height: SIZE }
}

fn inside_rounded(x: u32, y: u32, size: u32, r: u32) -> bool {
    let (x, y, size, r) = (x as i32, y as i32, size as i32, r as i32);
    let cx = x.clamp(r, size - 1 - r);
    let cy = y.clamp(r, size - 1 - r);
    let (dx, dy) = (x - cx, y - cy);
    dx * dx + dy * dy <= r * r
}
