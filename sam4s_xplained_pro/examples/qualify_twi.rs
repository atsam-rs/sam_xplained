//! Exercise both TWI controllers against a register device wired to both buses.
#![no_std]
#![no_main]

mod common;
use common::{clocks, disable_watchdog};
use cortex_m_rt::entry;
use embedded_hal::i2c::I2c;
use fugit::RateExtU32;
use sam4s_xplained_pro::hal::{
    self,
    gpio::{GpioExt, Ports},
    twi::{Twi0, Twi1},
};

#[no_mangle]
static mut TWI_COMMAND: u32 = 0;
#[no_mangle]
static mut TWI_RESULT: u32 = 0;

fn check(bus: &mut impl I2c, address: u8, register: u8, expected: u8) -> bool {
    let mut byte = [0];
    bus.write_read(address, &[register], &mut byte).is_ok() && byte[0] == expected
}

#[entry]
fn main() -> ! {
    let p = hal::pac::Peripherals::take().unwrap();
    disable_watchdog(p.WDT);
    let mut clocks = clocks(p.PMC, &p.SUPC, &p.EFC0, &p.EFC1).peripheral_clocks;
    let pins = Ports::new(
        (p.PIOA, clocks.pio_a.into_enabled_clock()),
        (p.PIOB, clocks.pio_b.into_enabled_clock()),
        (p.PIOC, clocks.pio_c.into_enabled_clock()),
    )
    .split();
    let io = &p.MATRIX;
    let mut twi0 = Twi0::new(
        p.TWI0,
        clocks.twi_0.into_enabled_clock(),
        (
            pins.pa3.into_peripheral_function_a(io),
            pins.pa4.into_peripheral_function_a(io),
        ),
        100.kHz(),
    )
    .unwrap();
    let mut twi1 = Twi1::new(
        p.TWI1,
        clocks.twi_1.into_enabled_clock(),
        (
            pins.pb4.into_peripheral_function_a(io),
            pins.pb5.into_peripheral_function_a(io),
        ),
        400.kHz(),
    )
    .unwrap();

    let [_, address, register, expected] = loop {
        let command = unsafe { core::ptr::addr_of!(TWI_COMMAND).read_volatile() }.to_be_bytes();
        if command[0] == 0xa5 {
            break command;
        }
    };
    let result = u32::from(check(&mut twi0, address, register, expected))
        | (u32::from(check(&mut twi1, address, register, expected)) << 1);
    unsafe { core::ptr::addr_of_mut!(TWI_RESULT).write_volatile(0x100 | result) };
    loop {
        cortex_m::asm::wfi();
    }
}
