use rp235x_hal::{
    Clock as _, Watchdog,
    clocks::{ClockSource as _, ClocksManager},
    fugit::{HertzU32, RateExtU32 as _},
    pac,
    pll::{self, setup_pll_blocking},
    xosc::setup_xosc_blocking,
};

const XTAL_FREQ_HZ: u32 = 12_000_000u32;

/// PLL settings for sys_pll. frequency is multiple of 48MHz for USB use
const PLL_CONFIG_SYS: pll::PLLConfig = pll::PLLConfig {
    // 1200MHz / 5 = 240MHz
    vco_freq: HertzU32::MHz(1200),
    refdiv: 1,
    post_div1: 5,
    post_div2: 1,
};

/// PLL settings for hstx clock with 480p
/// 480p 60Hz, 252MHz bit clock
/// 12 * 126 / 12 = 126MHz
const PLL_CONFIG_HSTX_480P: pll::PLLConfig = pll::PLLConfig {
    vco_freq: HertzU32::MHz(1512),
    refdiv: 1,
    post_div1: 6,
    post_div2: 2,
};

/// PLL settings for hstx clock with 720p
/// 720p 60Hz, 742.5MHz bit clock
/// 12 * 124 / 4 = 372MHz ~ 371.25MHz
#[allow(dead_code)]
const PLL_CONFIG_HSTX_720P: pll::PLLConfig = pll::PLLConfig {
    vco_freq: HertzU32::MHz(1488),
    refdiv: 1,
    post_div1: 4,
    post_div2: 1,
};

pub fn init_clocks(
    xosc_dev: pac::XOSC,
    watchdog: pac::WATCHDOG,
    clocks_dev: pac::CLOCKS,
    pll_sys_dev: pac::PLL_SYS,
    pll_usb_dev: pac::PLL_USB,
    resets: &mut pac::RESETS,
) -> ClocksManager {
    let mut watchdog = Watchdog::new(watchdog);

    let xosc = setup_xosc_blocking(xosc_dev, XTAL_FREQ_HZ.Hz()).unwrap();

    // Configure watchdog tick generation to tick over every microsecond
    watchdog.enable_tick_generation((XTAL_FREQ_HZ / 1_000_000) as u16);

    let mut clocks = ClocksManager::new(clocks_dev);

    let pll_sys = pll::setup_pll_blocking(
        pll_sys_dev,
        xosc.operating_frequency(),
        PLL_CONFIG_SYS,
        &mut clocks,
        resets,
    )
    .unwrap();

    let pll_usb = setup_pll_blocking(
        pll_usb_dev,
        xosc.operating_frequency(),
        PLL_CONFIG_HSTX_480P,
        &mut clocks,
        resets,
    )
    .unwrap();

    clocks
        .reference_clock
        .configure_clock(&xosc, xosc.get_freq())
        .unwrap();

    clocks
        .system_clock
        .configure_clock(&pll_sys, pll_sys.get_freq())
        .unwrap();

    clocks
        .usb_clock
        .configure_clock(&pll_sys, pll_sys.get_freq())
        .unwrap();

    clocks
        .adc_clock
        .configure_clock(&pll_sys, pll_sys.get_freq())
        .unwrap();

    // use PLL USB for HSTX clock
    clocks
        .hstx_clock
        .configure_clock(&pll_usb, pll_usb.get_freq())
        .unwrap();

    clocks
        .peripheral_clock
        .configure_clock(&clocks.system_clock, clocks.system_clock.freq())
        .unwrap();

    clocks
}
