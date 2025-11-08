use super::modes::ColorMode;

#[inline]
pub fn put_pixel(x: usize, y: usize, rgb: u32) {
    let fbcfg = unsafe { &super::FRAMEBUF_CONFIG };
    let ofs = y * fbcfg.bytes_per_line;

    let v = fbcfg.color_mode.encode(rgb);
    let framebuffer = unsafe { &mut super::FRAMEBUFFER };
    match fbcfg.color_mode {
        ColorMode::Rgb888 => {
            let index = ofs + x * 4;
            framebuffer[index..index + 4].copy_from_slice(&v.to_le_bytes());
        }
        // ColorMode::Rgb565 => {
        //     let index = x * 2;
        //     let v16 = v as u16;
        //     framebuffer[index..index + 2].copy_from_slice(&v16.to_le_bytes());
        // }
        ColorMode::Rgb332 | ColorMode::Gray8 => {
            let index = ofs + x;
            framebuffer[index] = v as u8;
        }
        ColorMode::Gray4 => {
            let index = ofs + x / 2;
            if x & 1 == 0 {
                // Even pixel - store in high nibble
                framebuffer[index] = (framebuffer[index] & 0x0F) | ((v as u8) << 4);
            } else {
                // Odd pixel - store in low nibble
                framebuffer[index] = (framebuffer[index] & 0xF0) | (v as u8);
            }
        }
    }
}

pub fn draw_char(x: usize, y: usize, ch: u8, rgb: u32) {
    let glyph = &FONT[(ch as usize) * 8..(ch as usize + 1) * 8];
    for (row, byte) in glyph.iter().enumerate() {
        for col in 0..4 {
            if (byte >> (7 - col)) & 1 == 1 {
                put_pixel(x + col, y + row, rgb);
            }
        }
    }
}

// 8x4 font
static FONT: &[u8; 128 * 8] = include_bytes!("../../misaki.bin");

pub fn scroll_up(amount: usize) {
    let fbcfg = unsafe { &super::FRAMEBUF_CONFIG };
    let framebuffer = unsafe { &mut super::FRAMEBUFFER };

    unsafe {
        // NOTE: Using copy instead of copy_nonoverlapping because the regions overlap
        core::ptr::copy(
            framebuffer.as_ptr().add(amount * fbcfg.bytes_per_line),
            framebuffer.as_mut_ptr(),
            (fbcfg.height - amount) * fbcfg.bytes_per_line,
        );
    }

    // Clear the bottom 'amount' lines
    for y in (fbcfg.height - amount)..(fbcfg.height) {
        let offset = y * fbcfg.bytes_per_line;
        for byte in &mut framebuffer[offset..offset + fbcfg.bytes_per_line] {
            *byte = 0;
        }
    }
}
