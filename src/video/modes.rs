use rp235x_hal::hstx;

pub enum VideoDimensions {
    /// 320x240 resolution, 24bpp
    Mode240p,

    /// 640x480 resolution, 8bpp
    Mode480p,

    /// 1280x720 resolution, 4bpp
    Mode720p,
}

pub fn configure_mode(
    dim: VideoDimensions,
    color: bool,
    hstx: &mut super::DviHstx<hstx::Disabled>,
) {
    let (timing, color, fbcfg) = match (dim, color) {
        (VideoDimensions::Mode240p, _) => (
            // same timings as 480p, just repeat pixels
            TimingConfig::STANDARD_480P,
            ColormodeConfig {
                enc_n_shift: 2, // repeat each pixel twice
                ..ColormodeConfig::COLOR_RGB888
            },
            FramebufConfig {
                color_mode: ColorMode::Rgb888,
                bytes_per_line: 320 * 4,
                line_repeats: 2,
            },
        ),
        (VideoDimensions::Mode480p, true) => (
            TimingConfig::STANDARD_480P,
            ColormodeConfig::COLOR_RGB332,
            FramebufConfig {
                color_mode: ColorMode::Rgb332,
                bytes_per_line: 640,
                line_repeats: 1,
            },
        ),
        (VideoDimensions::Mode480p, false) => (
            TimingConfig::STANDARD_480P,
            ColormodeConfig::GRAYSCALE_8BIT,
            FramebufConfig {
                color_mode: ColorMode::Gray8,
                bytes_per_line: 640,
                line_repeats: 1,
            },
        ),
        (VideoDimensions::Mode720p, _) => (
            TimingConfig::STANDARD_720P,
            ColormodeConfig::GRAYSCALE_4BIT,
            FramebufConfig {
                color_mode: ColorMode::Gray4,
                bytes_per_line: 1280 / 2,
                line_repeats: 1,
            },
        ),
    };

    unsafe { timing.configure_line_cmds() };

    hstx.configure_shifter(2, 5);
    hstx.configure_clk(5, 0);

    // setup tmds encoder
    hstx.enable_expander();
    // encoded data is 8bit*4items, raw data is 32bit*1item
    hstx.configure_expand_shifter(color.enc_shift, color.enc_n_shift, 0, 1);

    hstx.configure_tmds(
        (24 + color.b_pos + color.b_bits) % 32,
        color.b_bits - 1,
        (24 + color.g_pos + color.g_bits) % 32,
        color.g_bits - 1,
        (24 + color.r_pos + color.r_bits) % 32,
        color.r_bits - 1,
    );

    #[rustfmt::skip]
    {
        // clk
        hstx.configure_bit2(hstx::HstxBitConfig::Clk { inv: false });
        hstx.configure_bit3(hstx::HstxBitConfig::Clk { inv: true });
        // ch0
        hstx.configure_bit0(hstx::HstxBitConfig::Shift { sel_p: 0, sel_n: 1, inv: false });
        hstx.configure_bit1(hstx::HstxBitConfig::Shift { sel_p: 0, sel_n: 1, inv: true });
        // ch1
        hstx.configure_bit6(hstx::HstxBitConfig::Shift { sel_p: 10, sel_n: 11, inv: false });
        hstx.configure_bit7(hstx::HstxBitConfig::Shift { sel_p: 10, sel_n: 11, inv: true });
        // ch2
        hstx.configure_bit4(hstx::HstxBitConfig::Shift { sel_p: 20, sel_n: 21, inv: false });
        hstx.configure_bit5(hstx::HstxBitConfig::Shift { sel_p: 20, sel_n: 21, inv: true });
    }

    critical_section::with(|cs| {
        super::TIMING_CONFIG.borrow(cs).replace(timing);
        super::FRAMEBUF_CONFIG.borrow(cs).replace(fbcfg);
    });
}

pub enum ColorMode {
    Rgb888,
    // Rgb565,
    Rgb332,
    Gray8,
    Gray4,
}

pub struct FramebufConfig {
    pub color_mode: ColorMode,
    pub bytes_per_line: usize,
    pub line_repeats: u8,
}

impl FramebufConfig {
    pub const DUMMY: FramebufConfig = FramebufConfig {
        color_mode: ColorMode::Rgb888,
        bytes_per_line: 0,
        line_repeats: 0,
    };
}

pub struct TimingConfig {
    h_front_porch: u32,
    h_sync_width: u32,
    h_back_porch: u32,
    h_active: u32,
    v_front_porch: u32,
    v_sync_width: u32,
    v_back_porch: u32,
    v_active: u32,
}

impl TimingConfig {
    pub const ZERO_DUMMY: TimingConfig = TimingConfig {
        h_front_porch: 0,
        h_sync_width: 0,
        h_back_porch: 0,
        h_active: 0,
        v_front_porch: 0,
        v_sync_width: 0,
        v_back_porch: 0,
        v_active: 0,
    };

    const STANDARD_480P: TimingConfig = TimingConfig {
        h_front_porch: 16,
        h_sync_width: 96,
        h_back_porch: 48,
        h_active: 640,
        v_front_porch: 10,
        v_sync_width: 2,
        v_back_porch: 33,
        v_active: 480,
    };

    const STANDARD_720P: TimingConfig = TimingConfig {
        h_front_porch: 110,
        h_sync_width: 40,
        h_back_porch: 220,
        h_active: 1280,
        v_front_porch: 5,
        v_sync_width: 5,
        v_back_porch: 20,
        v_active: 720,
    };

    pub fn h_total(&self) -> u32 {
        self.h_front_porch + self.h_sync_width + self.h_back_porch + self.h_active
    }
    pub fn v_total(&self) -> u32 {
        self.v_front_porch + self.v_sync_width + self.v_back_porch + self.v_active
    }

    pub fn v_sync_range(&self) -> core::ops::Range<u32> {
        (self.v_front_porch)..(self.v_front_porch + self.v_sync_width)
    }
    pub fn v_porch_range(&self) -> core::ops::Range<u32> {
        // NOTE: contains sync
        0..self.v_front_porch + self.v_sync_width + self.v_back_porch
    }
    pub fn v_active_base(&self) -> u32 {
        self.v_front_porch + self.v_sync_width + self.v_back_porch
    }

    unsafe fn configure_line_cmds(&self) {
        const TMDS_CTRL_00: u32 = 0x354;
        const TMDS_CTRL_01: u32 = 0x0ab;
        const TMDS_CTRL_10: u32 = 0x154;
        const TMDS_CTRL_11: u32 = 0x2ab;

        const SYNC_V0_H0: u32 = TMDS_CTRL_00 | (TMDS_CTRL_00 << 10) | (TMDS_CTRL_00 << 20);
        const SYNC_V0_H1: u32 = TMDS_CTRL_01 | (TMDS_CTRL_00 << 10) | (TMDS_CTRL_00 << 20);
        const SYNC_V1_H0: u32 = TMDS_CTRL_10 | (TMDS_CTRL_00 << 10) | (TMDS_CTRL_00 << 20);
        const SYNC_V1_H1: u32 = TMDS_CTRL_11 | (TMDS_CTRL_00 << 10) | (TMDS_CTRL_00 << 20);

        unsafe {
            super::LINE_CMDS_V_PORCH = [
                hstx::EXPANDER_CMD_RAW_REPEAT | self.h_front_porch,
                SYNC_V1_H1,
                hstx::EXPANDER_CMD_RAW_REPEAT | self.h_sync_width,
                SYNC_V1_H0,
                hstx::EXPANDER_CMD_RAW_REPEAT | (self.h_back_porch + self.h_active),
                SYNC_V1_H1,
                hstx::EXPANDER_CMD_NOP,
            ];

            super::LINE_CMDS_V_PORCH_SYNC = [
                hstx::EXPANDER_CMD_RAW_REPEAT | self.h_front_porch,
                SYNC_V0_H1,
                hstx::EXPANDER_CMD_RAW_REPEAT | self.h_sync_width,
                SYNC_V0_H0,
                hstx::EXPANDER_CMD_RAW_REPEAT | (self.h_back_porch + self.h_active),
                SYNC_V0_H1,
                hstx::EXPANDER_CMD_NOP,
            ];

            super::LINE_CMDS_ACTIVE = [
                hstx::EXPANDER_CMD_RAW_REPEAT | self.h_front_porch,
                SYNC_V1_H1,
                hstx::EXPANDER_CMD_NOP,
                hstx::EXPANDER_CMD_RAW_REPEAT | self.h_sync_width,
                SYNC_V1_H0,
                hstx::EXPANDER_CMD_NOP,
                hstx::EXPANDER_CMD_RAW_REPEAT | self.h_back_porch,
                SYNC_V1_H1,
                hstx::EXPANDER_CMD_TMDS | self.h_active,
            ];
        }
    }
}

struct ColormodeConfig {
    // bits per channel and their positions
    r_bits: u8,
    g_bits: u8,
    b_bits: u8,
    // NOTE: position is in bits from LSB
    r_pos: u8,
    g_pos: u8,
    b_pos: u8,

    // encoding shifts
    enc_shift: u8,
    enc_n_shift: u8,
}

impl ColormodeConfig {
    const COLOR_RGB888: ColormodeConfig = ColormodeConfig {
        r_bits: 8,
        g_bits: 8,
        b_bits: 8,
        r_pos: 16,
        g_pos: 8,
        b_pos: 0,
        enc_shift: 0,
        enc_n_shift: 0,
    };

    const COLOR_RGB332: ColormodeConfig = ColormodeConfig {
        r_bits: 3,
        g_bits: 3,
        b_bits: 2,
        r_pos: 5,
        g_pos: 2,
        b_pos: 0,
        // 8bits * 4items
        enc_shift: 8,
        enc_n_shift: 4,
    };

    const GRAYSCALE_8BIT: ColormodeConfig = ColormodeConfig {
        r_bits: 8,
        g_bits: 8,
        b_bits: 8,
        r_pos: 0,
        g_pos: 0,
        b_pos: 0,
        // 8bits * 4items
        enc_shift: 8,
        enc_n_shift: 4,
    };

    const GRAYSCALE_4BIT: ColormodeConfig = ColormodeConfig {
        r_bits: 4,
        g_bits: 4,
        b_bits: 4,
        r_pos: 0,
        g_pos: 0,
        b_pos: 0,
        // 4bits * 8items
        enc_shift: 4,
        enc_n_shift: 8,
    };

    // const GRAYSCALE_2BIT: ColormodeConfig = ColormodeConfig {
    //     r_bits: 2,
    //     g_bits: 2,
    //     b_bits: 2,
    //     r_pos: 0,
    //     g_pos: 0,
    //     b_pos: 0,
    //     // 2bits * 16items
    //     enc_shift: 2,
    //     enc_n_shift: 16,
    // };
}
