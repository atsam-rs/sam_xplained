#![no_std]
#![no_main]

use panic_semihosting as _;

#[rtic::app(device = sam4e_xplained_pro::hal::pac, dispatchers = [TC5])]
mod app {
    use cortex_m_semihosting::hprintln;
    use rtic_monotonics::systick::prelude::*;
    use sam4e_xplained_pro::{
        hal::{clock::*, gpio::*, watchdog::*, OutputPin},
        Pins,
    };

    systick_monotonic!(Mono, 1_000);

    #[shared]
    struct Shared {}

    #[local]
    struct Local {
        led0: Pd22<Output<OpenDrain>>,
    }

    #[init]
    fn init(cx: init::Context) -> (Shared, Local) {
        let peripherals = cx.device;
        Watchdog::new(peripherals.WDT).disable();

        let mut clocks = ClockController::new(
            peripherals.PMC,
            &peripherals.SUPC,
            &peripherals.EFC,
            MainClock::RcOscillator12Mhz,
            SlowClock::RcOscillator32Khz,
        );
        let clock_hz = get_master_clock_frequency().raw();
        hprintln!("CPU Clock: {}", clock_hz);
        let ports = Ports::new(
            (
                peripherals.PIOA,
                clocks.peripheral_clocks.pio_a.into_enabled_clock(),
            ),
            (
                peripherals.PIOB,
                clocks.peripheral_clocks.pio_b.into_enabled_clock(),
            ),
            (
                peripherals.PIOC,
                clocks.peripheral_clocks.pio_c.into_enabled_clock(),
            ),
            (
                peripherals.PIOD,
                clocks.peripheral_clocks.pio_d.into_enabled_clock(),
            ),
            (
                peripherals.PIOE,
                clocks.peripheral_clocks.pio_e.into_enabled_clock(),
            ),
        );
        let mut pins = Pins::new(ports, &peripherals.MATRIX);
        pins.led0.set_high().unwrap();
        Mono::start(cx.core.SYST, clock_hz);
        blink_led::spawn().unwrap();
        (Shared {}, Local { led0: pins.led0 })
    }

    #[task(local = [led0])]
    async fn blink_led(cx: blink_led::Context) {
        let led = cx.local.led0;
        Mono::delay(1_000.millis()).await;
        loop {
            led.set_low().unwrap();
            Mono::delay(50.millis()).await;
            led.set_high().unwrap();
            Mono::delay(500.millis()).await;
        }
    }
}
