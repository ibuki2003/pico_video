#![no_std]
#![no_main]
#![allow(static_mut_refs)]

use defmt_rtt as _;
use embedded_hal::{delay::DelayNs, digital::OutputPin};
use panic_probe as _;
use pico_video::{clocks, video::graphics};
use rp235x_hal::{self as hal, Clock as _, dma::DMAExt as _, typelevel::OptionTSome};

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

    let mut x = 0;
    let mut y = 0;

    let mut uart = hal::uart::UartPeripheral::new(
        pac.UART0,
        (
            pins.gpio0.into_function(),
            pins.gpio1.into_pull_up_input().into_function(),
        ),
        &mut pac.RESETS,
    )
    .enable(
        hal::uart::common_configs::_115200_8_N_1,
        clocks.peripheral_clock.freq(),
    )
    .unwrap();
    uart.set_fifos(true);

    unsafe {
        pico_video::video::FRAMEBUFFER.fill(0);
    }

    // Configure GPIO25 as an output
    // let mut led_pin = pins.gpio25.into_push_pull_output();
    loop {
        let mut buf = [0; 1];
        uart.read_full_blocking(&mut buf).unwrap();
        defmt::info!("Received byte: {:a}", buf);

        match buf[0] {
            12 => {
                // Ctrl-L: Clear screen
                x = 0;
                y = 0;
                unsafe {
                    pico_video::video::FRAMEBUFFER.fill(0);
                }
            }
            10 | 13 => {
                // Newline
                x = 0;
                y += 8;
                if y >= 480 {
                    // y = 0;
                    y -= 8;
                    graphics::scroll_up(8);
                }
            }
            0..=31 => {
                // Control characters - ignore
            }
            _ => {
                graphics::draw_char(x, y, buf[0], 0x00FF00);
                x += 4;
                if x >= 640 {
                    x = 0;
                    y += 8;
                    if y >= 480 {
                        // y = 0;
                        y -= 8;
                        graphics::scroll_up(8);
                    }
                }
            }
        }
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
