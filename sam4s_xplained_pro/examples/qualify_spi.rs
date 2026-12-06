//! SPI slave test using four jumper wires and the board's GPIO as the master.
#![no_std]
#![no_main]

mod common;
use common::{clocks, disable_watchdog};
use cortex_m_rt::entry;
use embedded_hal::delay::DelayNs;
use embedded_hal::digital::{InputPin, OutputPin};
use sam4s_xplained_pro::hal::{
    delay::Delay,
    gpio::{GpioExt, Ports},
    hal::spi::{FullDuplex, MODE_0},
    spi::{BitWidth, SpiSlave},
};

#[no_mangle]
static mut SPI_RESULT: u32 = 0;

#[entry]
fn main() -> ! {
    let p = sam4s_xplained_pro::hal::pac::Peripherals::take().unwrap();
    disable_watchdog(p.WDT);
    let mut clocks = clocks(p.PMC, &p.SUPC, &p.EFC0, &p.EFC1).peripheral_clocks;
    let pins = Ports::new(
        (p.PIOA, clocks.pio_a.into_enabled_clock()),
        (p.PIOB, clocks.pio_b.into_enabled_clock()),
        (p.PIOC, clocks.pio_c.into_enabled_clock()),
    )
    .split();
    let io = &p.MATRIX;
    let mut delay = Delay::new(cortex_m::Peripherals::take().unwrap().SYST);
    // Deassert the master chip-select before muxing the slave pins.
    let mut select = pins.pa25.into_push_pull_output(io);
    let mut clock = pins.pa24.into_push_pull_output(io);
    let mut mosi = pins.pa22.into_push_pull_output(io);
    let mut miso = pins.pa21.into_floating_input(io);
    select.set_high().unwrap();
    clock.set_low().unwrap();
    mosi.set_low().unwrap();
    let mut spi = SpiSlave::new(
        p.SPI,
        clocks.spi.into_enabled_clock(),
        (
            pins.pa12.into_peripheral_function_a(io),
            pins.pa13.into_peripheral_function_a(io),
            pins.pa14.into_peripheral_function_a(io),
            pins.pa11.into_peripheral_function_a(io),
        ),
        MODE_0,
        BitWidth::Width8Bit,
    );

    let mut expected = 0xa5;
    for (index, byte) in [0x96u8, 0x39, 0xf0, 0x00, 0xff].into_iter().enumerate() {
        if spi.send(expected.into()).is_err() {
            finish(0x100 + index as u32);
        }
        let mut input = 0u8;
        select.set_low().unwrap();
        for bit in (0..8).rev() {
            mosi.set_state((byte & (1 << bit) != 0).into()).unwrap();
            delay.delay_us(10);
            clock.set_high().unwrap();
            delay.delay_us(10);
            input = (input << 1) | u8::from(miso.is_high().unwrap());
            clock.set_low().unwrap();
        }
        select.set_high().unwrap();
        delay.delay_us(20);
        if spi.read() != Ok(u16::from(byte)) || input != expected {
            finish(0x200 + index as u32);
        }
        expected = byte;
    }
    finish(1);
}

fn finish(value: u32) -> ! {
    unsafe { core::ptr::addr_of_mut!(SPI_RESULT).write_volatile(value) };
    loop {
        cortex_m::asm::wfi();
    }
}
