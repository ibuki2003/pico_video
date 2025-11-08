use core::cell::RefCell;

use critical_section::Mutex;
use rp235x_hal::{
    dma::{self, SingleChannel},
    gpio,
    hstx::{self, HstxPins},
    typelevel::OptionTSome,
};

pub mod modes;

const FRAMEBUFFER_SIZE: usize = 1280 * 720 / 2;
#[unsafe(link_section = ".vram")]
pub static mut FRAMEBUFFER: [u8; FRAMEBUFFER_SIZE] = [0; FRAMEBUFFER_SIZE];

static mut LINE_CMDS_V_PORCH: [u32; 7] = [0; 7];
static mut LINE_CMDS_V_PORCH_SYNC: [u32; 7] = [0; 7];
static mut LINE_CMDS_ACTIVE: [u32; 9] = [0; 9];
static TIMING_CONFIG: Mutex<RefCell<modes::TimingConfig>> =
    Mutex::new(RefCell::new(modes::TimingConfig::ZERO_DUMMY));
static FRAMEBUF_CONFIG: Mutex<RefCell<modes::FramebufConfig>> =
    Mutex::new(RefCell::new(modes::FramebufConfig::DUMMY));

type HstxDmaTransfer<'a> = dma::double_buffer::Transfer<
    dma::Channel<dma::CH0>,
    dma::Channel<dma::CH1>,
    &'a [u32],
    DviHstx<hstx::Enabled>,
    dma::double_buffer::ReadNext<&'a [u32]>,
>;

static HSTX_TRANSFER: Mutex<RefCell<Option<HstxDmaTransfer<'static>>>> =
    Mutex::new(RefCell::new(None));

pub type DviHstxPins = HstxPins<
    OptionTSome<gpio::Pin<gpio::bank0::Gpio12, gpio::FunctionHstx, gpio::PullDown>>,
    OptionTSome<gpio::Pin<gpio::bank0::Gpio13, gpio::FunctionHstx, gpio::PullDown>>,
    OptionTSome<gpio::Pin<gpio::bank0::Gpio14, gpio::FunctionHstx, gpio::PullDown>>,
    OptionTSome<gpio::Pin<gpio::bank0::Gpio15, gpio::FunctionHstx, gpio::PullDown>>,
    OptionTSome<gpio::Pin<gpio::bank0::Gpio16, gpio::FunctionHstx, gpio::PullDown>>,
    OptionTSome<gpio::Pin<gpio::bank0::Gpio17, gpio::FunctionHstx, gpio::PullDown>>,
    OptionTSome<gpio::Pin<gpio::bank0::Gpio18, gpio::FunctionHstx, gpio::PullDown>>,
    OptionTSome<gpio::Pin<gpio::bank0::Gpio19, gpio::FunctionHstx, gpio::PullDown>>,
>;

pub type DviHstx<S> = hstx::Hstx<S, DviHstxPins>;

static mut DMA_V_SCANLINE: u32 = 0;

pub fn start(
    mut hstx: DviHstx<hstx::Disabled>,
    mut ch0: dma::Channel<dma::CH0>,
    mut ch1: dma::Channel<dma::CH1>,
    dim: modes::VideoDimensions,
    color: bool,
) {
    // Configure HSTX for DVI output
    modes::configure_mode(dim, color, &mut hstx);

    let hstx = hstx.enable();

    ch0.enable_irq0();
    ch1.enable_irq0();

    // first 2 lines
    let transfer =
        dma::double_buffer::Config::new((ch0, ch1), unsafe { &LINE_CMDS_V_PORCH[..] }, hstx)
            .start()
            .read_next(unsafe { &LINE_CMDS_V_PORCH[..] });
    unsafe {
        DMA_V_SCANLINE = 2;
    }

    critical_section::with(|cs| {
        HSTX_TRANSFER.borrow(cs).replace(Some(transfer));
    });

    unsafe {
        cortex_m::peripheral::NVIC::unmask(rp235x_hal::pac::Interrupt::DMA_IRQ_0);
    }
}

/// Change video mode.
/// This will terminate the current video output and start a new one.
pub fn change_mode(dim: modes::VideoDimensions, color: bool) {
    critical_section::with(|cs| {
        let tfr = HSTX_TRANSFER.borrow(cs).take().unwrap();

        // waiting will take long time, but we will break video sync anyway, so it's fine
        let (_, tfr) = tfr.wait();
        let (ch0, ch1, _, hstx) = tfr.wait();

        let hstx = hstx.disable();
        start(hstx, ch0, ch1, dim, color);
    });
}

use rp235x_hal::pac::interrupt;
#[interrupt]
fn DMA_IRQ_0() {
    static mut NEXT_SEND_FRAMEBUF: bool = false;

    // COUNTER.fetch_add(1, core::sync::atomic::Ordering::Relaxed);

    critical_section::with(|cs| {
        if let Some(mut transfer) = HSTX_TRANSFER.borrow(cs).take() {
            if !transfer.check_irq0() || !transfer.is_done() {
                HSTX_TRANSFER.borrow(cs).replace(Some(transfer));
                return;
            }

            let timing_info = TIMING_CONFIG.borrow(cs).borrow();

            let v_line = unsafe { DMA_V_SCANLINE };

            let (_, next_transfer) = transfer.wait();

            let next_slice = if timing_info.v_sync_range().contains(&v_line) {
                *NEXT_SEND_FRAMEBUF = false;
                unsafe { &LINE_CMDS_V_PORCH_SYNC[..] }
            } else if timing_info.v_porch_range().contains(&v_line) {
                *NEXT_SEND_FRAMEBUF = false;
                unsafe { &LINE_CMDS_V_PORCH[..] }
            } else if !*NEXT_SEND_FRAMEBUF {
                *NEXT_SEND_FRAMEBUF = true;
                unsafe { &LINE_CMDS_ACTIVE[..] }
            } else {
                *NEXT_SEND_FRAMEBUF = false;
                let fbcfg = FRAMEBUF_CONFIG.borrow(cs).borrow();
                let row = (v_line - timing_info.v_active_base()) as usize;
                let slice_begin = fbcfg.bytes_per_line * (row / fbcfg.line_repeats as usize);
                debug_assert!(slice_begin.is_multiple_of(4));
                unsafe {
                    #[allow(static_mut_refs)]
                    core::slice::from_raw_parts(
                        FRAMEBUFFER.as_ptr().add(slice_begin) as *const u32,
                        fbcfg.bytes_per_line / 4,
                    )
                }
            };

            HSTX_TRANSFER
                .borrow(cs)
                .replace(Some(next_transfer.read_next(next_slice)));

            if !*NEXT_SEND_FRAMEBUF {
                unsafe {
                    DMA_V_SCANLINE = (DMA_V_SCANLINE + 1) % timing_info.v_total();
                }
            }
        }
    });
}
