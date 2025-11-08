#![no_std]
#![no_main]

use defmt_rtt as _;
use embedded_hal::{delay::DelayNs, digital::OutputPin};
use panic_probe as _;
use pico_video::clocks;
use rp235x_hal::{self as hal, dma::DMAExt as _, typelevel::OptionTSome};

#[unsafe(link_section = ".start_block")]
#[used]
pub static IMAGE_DEF: hal::block::ImageDef = hal::block::ImageDef::secure_exe();

#[hal::entry]
fn main() -> ! {
    // Grab our singleton objects
    let mut pac = hal::pac::Peripherals::take().unwrap();

    let clocks = clocks::init_clocks(
        pac.XOSC,
        pac.WATCHDOG,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
    );

    let mut timer = hal::Timer::new_timer0(pac.TIMER0, &mut pac.RESETS, &clocks);

    // The single-cycle I/O block controls our GPIO pins
    let sio = hal::Sio::new(pac.SIO);

    // Set the pins to their default state
    let pins = hal::gpio::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );

    let hstx = hal::hstx::Hstx::new(
        pac.HSTX_CTRL,
        pac.HSTX_FIFO,
        hal::hstx::HstxPins {
            bit0: OptionTSome(pins.gpio12.into_function()),
            bit1: OptionTSome(pins.gpio13.into_function()),
            bit2: OptionTSome(pins.gpio14.into_function()),
            bit3: OptionTSome(pins.gpio15.into_function()),
            bit4: OptionTSome(pins.gpio16.into_function()),
            bit5: OptionTSome(pins.gpio17.into_function()),
            bit6: OptionTSome(pins.gpio18.into_function()),
            bit7: OptionTSome(pins.gpio19.into_function()),
        },
        &mut pac.RESETS,
    );

    let channels = pac.DMA.split(&mut pac.RESETS);

    pico_video::video::start(
        hstx,
        channels.ch0,
        channels.ch1,
        pico_video::video::modes::VideoDimensions::Mode480p,
        true,
    );

    let mut i = 0;
    let mut x = 12345;

    // Configure GPIO25 as an output
    let mut led_pin = pins.gpio25.into_push_pull_output();
    loop {
        for _ in 0..10 {
            // xorshift
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            unsafe {
                pico_video::video::FRAMEBUFFER[i] = (x & 0xFF) as u8;
            }
            i += 1;
            i %= 640 * 480;
            if i.is_multiple_of(10000) {
                defmt::info!("Count: {}", i);
            }
        }
        timer.delay_ms(1);
    }
}

/// Program metadata for `picotool info`
#[unsafe(link_section = ".bi_entries")]
#[used]
pub static PICOTOOL_ENTRIES: [hal::binary_info::EntryAddr; 5] = [
    hal::binary_info::rp_cargo_bin_name!(),
    hal::binary_info::rp_cargo_version!(),
    hal::binary_info::rp_program_description!(c"Blinky Example"),
    hal::binary_info::rp_cargo_homepage_url!(),
    hal::binary_info::rp_program_build_attribute!(),
];

// End of file
