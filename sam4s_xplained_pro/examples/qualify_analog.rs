//! Physical PWM and DAC/ACC loopbacks using the qualification fixture.
#![no_std]
#![no_main]

mod common;
use common::{clocks, disable_watchdog};
use cortex_m::peripheral::DWT;
use cortex_m_rt::entry;
use embedded_hal::{delay::DelayNs, digital::InputPin, pwm::SetDutyCycle};
use fugit::RateExtU32;
use sam4s_xplained_pro::hal::{
    acc::{Comparator, Edge, Hysteresis, Negative, Positive},
    dacc::{Channel, Dacc, Trigger},
    delay::Delay,
    gpio::{GpioExt, Ports},
    pwm::{Clock, Config, Divider, Pwm},
};

#[no_mangle]
static mut ANALOG_STAGE: u32 = 0;

fn stage(value: u32) {
    unsafe { core::ptr::addr_of_mut!(ANALOG_STAGE).write_volatile(value) };
}

fn wait_level(pin: &mut impl InputPin, level: bool) -> u32 {
    let start = DWT::cycle_count();
    while pin.is_high().ok() != Some(level) {
        assert!(DWT::cycle_count().wrapping_sub(start) < 2_000_000);
    }
    DWT::cycle_count()
}

fn measure(pin: &mut impl InputPin, high_percent: u32) {
    wait_level(pin, false);
    let start = wait_level(pin, true);
    let end_high = wait_level(pin, false);
    let end = wait_level(pin, true);
    let period = end.wrapping_sub(start);
    let duty = end_high.wrapping_sub(start) * 100 / period;
    // 1 kHz PWM with a 60 MHz CPU clock.
    assert!((58_000..=62_000).contains(&period));
    assert!(duty.abs_diff(high_percent) <= 3);
}

#[entry]
fn main() -> ! {
    let p = sam4s_xplained_pro::hal::pac::Peripherals::take().unwrap();
    disable_watchdog(p.WDT);
    let mut core = cortex_m::Peripherals::take().unwrap();
    let mut clocks = clocks(p.PMC, &p.SUPC, &p.EFC0, &p.EFC1).peripheral_clocks;
    let pins = Ports::new(
        (p.PIOA, clocks.pio_a.into_enabled_clock()),
        (p.PIOB, clocks.pio_b.into_enabled_clock()),
        (p.PIOC, clocks.pio_c.into_enabled_clock()),
    )
    .split();
    let io = &p.MATRIX;
    let mut delay = Delay::new(core.SYST);
    core.DCB.enable_trace();
    core.DWT.enable_cycle_counter();

    let mut pwm = Pwm::new(p.PWM, clocks.pwm.into_enabled_clock());
    pwm.set_shared_clocks(
        Some(Divider {
            prescaler: 0,
            divider: 3,
        }),
        Some(Divider {
            prescaler: 1,
            divider: 2,
        }),
    )
    .unwrap();
    let mut high_input = pins.pc21.into_floating_input(io);
    let mut low_input = pins.pc22.into_floating_input(io);
    let mut high = pins.pa23.into_peripheral_function_b(io);
    let mut low = pins.pa19.into_peripheral_function_b(io);
    for source in [Clock::A, Clock::B] {
        let mut output = pwm
            .channels()
            .ch0
            .complementary(
                high,
                low,
                Config {
                    clock: source,
                    frequency: 1.kHz(),
                    center_aligned: false,
                    inverted: false,
                },
            )
            .unwrap();
        output.set_duty_cycle_percent(25).unwrap();
        output.enable();
        delay.delay_ms(4);
        measure(&mut high_input, 25);
        measure(&mut low_input, 75);
        output.set_duty_cycle_percent(60).unwrap();
        delay.delay_ms(4);
        measure(&mut high_input, 60);
        measure(&mut low_input, 40);
        (high, low) = output.release();
    }
    stage(1);

    let mut dac = Dacc::new(
        p.DACC,
        clocks.dacc.into_enabled_clock(),
        Some(pins.pb13.into_floating_input(io).into_extra_function(io)),
        Some(pins.pb14.into_floating_input(io).into_extra_function(io)),
        Trigger::FreeRunning,
    )
    .unwrap();
    let mut acc = Comparator::new(
        p.ACC,
        clocks.acc.into_enabled_clock(),
        Positive::Ad0(pins.pa17.into_floating_input(io).into_extra_function(io)),
        Negative::Dac1,
        Edge::Either,
        Hysteresis::Level1,
        true,
    );
    // Refresh both channels continuously while waiting for their outputs and
    // the comparator to settle. DAC0 is wired back to AD0.
    for (sample, above) in [(512, false), (3584, true), (1024, false)] {
        for _ in 0..150 {
            nb::block!(dac.write(Channel::Dac0, sample)).unwrap();
            nb::block!(dac.write(Channel::Dac1, 2048)).unwrap();
            delay.delay_us(2);
        }
        assert_eq!(
            nb::block!(acc.status()).unwrap().positive_above_negative,
            above
        );
    }
    stage(2);
    loop {
        cortex_m::asm::wfi();
    }
}
