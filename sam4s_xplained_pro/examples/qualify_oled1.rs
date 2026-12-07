//! Drive the OLED1 display, buttons, and LEDs on SAM4S Xplained Pro EXT1.
#![no_std]
#![no_main]

mod common;

use common::{clocks, disable_watchdog};
use core::fmt::Write;
use cortex_m_rt::entry;
use embedded_hal::{
    delay::DelayNs,
    digital::{InputPin, OutputPin, PinState},
};
use embedded_hal_bus::spi::ExclusiveDevice;
use fugit::RateExtU32;
use sam4s_xplained_pro::hal::{
    self,
    delay::Delay,
    gpio::{GpioExt, Ports},
    spi::{BitWidth, ChipSelectActive, ChipSelectSettings, PeripheralSelectMode, SpiMaster, SpiU8},
};
use ssd1306::{
    prelude::{DisplayConfig, DisplayRotation, DisplaySize128x32, SPIInterface},
    Ssd1306,
};

#[no_mangle]
static mut OLED1_STAGE: u32 = 0;

#[no_mangle]
static mut OLED1_BUTTONS_SEEN: u32 = 0;

fn stage(value: u32) {
    unsafe { core::ptr::addr_of_mut!(OLED1_STAGE).write_volatile(value) };
}

#[entry]
fn main() -> ! {
    let p = hal::pac::Peripherals::take().unwrap();
    disable_watchdog(p.WDT);
    let core = cortex_m::Peripherals::take().unwrap();
    let mut delay = Delay::new(core.SYST);
    let mut clocks = clocks(p.PMC, &p.SUPC, &p.EFC0, &p.EFC1).peripheral_clocks;
    let pins = Ports::new(
        (p.PIOA, clocks.pio_a.into_enabled_clock()),
        (p.PIOB, clocks.pio_b.into_enabled_clock()),
        (p.PIOC, clocks.pio_c.into_enabled_clock()),
    )
    .split();
    let io = &p.MATRIX;

    let mut button1 = pins.pa1.into_pull_up_input(io);
    let mut button2 = pins.pa17.into_pull_up_input(io);
    let mut button3 = pins.pa18.into_pull_up_input(io);
    let mut led1 = pins.pa23.into_push_pull_output(io);
    let mut led2 = pins.pa19.into_push_pull_output(io);
    let mut led3 = pins.pa25.into_push_pull_output(io);
    led1.set_high().unwrap();
    led2.set_high().unwrap();
    led3.set_high().unwrap();

    let mut cs = pins.pa11.into_push_pull_output(io);
    cs.set_high().unwrap();
    let dc = pins.pa24.into_push_pull_output(io);
    let mut reset = pins.pa6.into_push_pull_output(io);

    // The display has no MISO connection, but the SPI master still owns PA12.
    let mut spi = SpiMaster::<SpiU8>::new(
        p.SPI,
        clocks.spi.into_enabled_clock(),
        pins.pa12.into_peripheral_function_a(io),
        pins.pa13.into_peripheral_function_a(io),
        pins.pa14.into_peripheral_function_a(io),
        PeripheralSelectMode::Fixed,
        false,
        false,
        0,
    );
    spi.set_mode_fault_detection(false);
    spi.cs_setup(
        0,
        ChipSelectSettings::new(
            hal::hal::spi::MODE_0,
            ChipSelectActive::InactiveAfterEachTransfer,
            BitWidth::Width8Bit,
            4.MHz(),
            0,
            0,
        ),
    )
    .unwrap();
    spi.cs_select(0).unwrap();
    stage(1);

    let device = ExclusiveDevice::new_no_delay(spi, cs).unwrap();
    let interface = SPIInterface::new(device, dc);
    let mut display =
        Ssd1306::new(interface, DisplaySize128x32, DisplayRotation::Rotate0).into_terminal_mode();
    display.reset(&mut reset, &mut delay).unwrap();
    display.init().unwrap();
    display.clear().unwrap();
    display.write_str("OLED1 on EXT1").unwrap();
    stage(2);

    let mut previous = None;
    let mut seen = 0;
    loop {
        let buttons = [
            button1.is_low().unwrap(),
            button2.is_low().unwrap(),
            button3.is_low().unwrap(),
        ];
        if previous != Some(buttons) {
            let [first, second, third] = buttons;
            led1.set_state(PinState::from(!first)).unwrap();
            led2.set_state(PinState::from(!second)).unwrap();
            led3.set_state(PinState::from(!third)).unwrap();

            display.set_position(0, 2).unwrap();
            write!(
                display,
                "Pressed: {} {} {}",
                if first { '1' } else { '-' },
                if second { '2' } else { '-' },
                if third { '3' } else { '-' }
            )
            .unwrap();
            seen |= u32::from(first) | (u32::from(second) << 1) | (u32::from(third) << 2);
            unsafe { core::ptr::addr_of_mut!(OLED1_BUTTONS_SEEN).write_volatile(seen) };
            previous = Some(buttons);
            stage(3);
        }
        delay.delay_ms(20);
    }
}
