#![no_std]
#![no_main]

mod common;

use common::{clocks, disable_watchdog};
use cortex_m_rt::entry;
use embedded_hal::pwm::SetDutyCycle;
use embedded_hal_nb::serial::{Read, Write};
use fugit::RateExtU32;
use sam4s_xplained_pro::hal;

use hal::{
    backup::BackupRegisters,
    cache::{Cache, MonitorEvent},
    chipid::{ChipId, Model},
    crccu::{Crc, Polynomial},
    dacc::{Dacc, Trigger},
    gpio::{GpioExt, Ports},
    hal::spi::FullDuplex,
    pwm::{Clock, Config, Pwm},
    reset::ResetController,
    rtc::Rtc,
    spi::{BitWidth, ChipSelectActive, ChipSelectSettings, PeripheralSelectMode, SpiMaster, SpiU8},
    ssc::{Pins as SscPins, Ssc},
    supply::{Debounce, SupplyController, WakeLevel},
    usart::{Config as UsartConfig, Usart1},
};

/// Last successful check, visible from the debugger. 10 means all checks passed.
#[no_mangle]
static mut PERIPHERAL_STAGE: u32 = 0;

fn stage(value: u32) {
    unsafe { core::ptr::addr_of_mut!(PERIPHERAL_STAGE).write_volatile(value) };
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

    let mut config = UsartConfig::new(115_200);
    config.local_loopback = true;
    let mut serial = Usart1::new(
        p.USART1,
        clocks.usart_1.into_enabled_clock(),
        (
            pins.pa21.into_peripheral_function_a(io),
            pins.pa22.into_peripheral_function_a(io),
        ),
        config,
    )
    .unwrap();
    for byte in b"SAM4S" {
        nb::block!(serial.write(*byte)).unwrap();
        assert_eq!(nb::block!(serial.read()).unwrap(), *byte);
    }
    nb::block!(serial.flush()).unwrap();
    let (_, (rx, tx)) = serial.release();
    let _ = (rx.into_floating_input(io), tx.into_floating_input(io));
    stage(1);

    let mut spi = SpiMaster::<SpiU8>::new(
        p.SPI,
        clocks.spi.into_enabled_clock(),
        pins.pa12.into_peripheral_function_a(io),
        pins.pa13.into_peripheral_function_a(io),
        pins.pa14.into_peripheral_function_a(io),
        PeripheralSelectMode::Variable,
        true,
        true,
        0,
    );
    for cs in 0..4 {
        spi.cs_setup(
            cs,
            ChipSelectSettings::new(
                hal::hal::spi::MODE_0,
                ChipSelectActive::ActiveOnConsecutiveTransfers,
                BitWidth::Width8Bit,
                1.MHz(),
                0,
                0,
            ),
        )
        .unwrap();
        spi.cs_select(cs).unwrap();
        let byte = 0xa0 + cs;
        nb::block!(spi.send(byte.into())).unwrap();
        assert_eq!(u8::from(nb::block!(spi.read()).unwrap()), byte);
    }
    stage(2);

    let rtc = Rtc::new(p.RTC);
    let first = rtc.now().unwrap();
    while rtc.now().unwrap().second == first.second {}
    stage(3);

    let mut pwm = Pwm::new(p.PWM, clocks.pwm.into_enabled_clock());
    let mut output = pwm
        .channels()
        .ch0
        .high(
            pins.pa23.into_peripheral_function_b(io),
            Config {
                clock: Clock::Master { prescaler: 0 },
                frequency: 1.kHz(),
                center_aligned: false,
                inverted: false,
            },
        )
        .unwrap();
    output.set_duty_cycle_percent(25).unwrap();
    output.enable();
    assert!(output.is_enabled());
    output.set_duty_cycle_percent(50).unwrap();
    stage(4);

    let _ = clocks.tc_0.into_enabled_clock();
    // TIOA0 rises at RC and falls at RA. The trigger stays internal to the MCU.
    unsafe {
        p.TC0.wave_eq_1_cmr0_wave_eq_1().write_with_zero(|w| {
            w.wave()
                .set_bit()
                .wavsel()
                .up_rc()
                .acpa()
                .clear()
                .acpc()
                .set()
        });
        p.TC0.ra0.write_with_zero(|w| w.bits(1500));
        p.TC0.rc0.write_with_zero(|w| w.bits(3000));
        p.TC0
            .ccr0
            .write_with_zero(|w| w.clken().set_bit().swtrg().set_bit());
    }
    let dac = Dacc::new(
        p.DACC,
        clocks.dacc.into_enabled_clock(),
        Some(pins.pb13.into_floating_input(io).into_extra_function(io)),
        None,
        Trigger::Tc0Channel0,
    )
    .unwrap();
    static WAVE: [u16; 8] = [0, 512, 1024, 2048, 4095, 2048, 1024, 512];
    let dma = match dac.start_dma(&WAVE) {
        Ok(dma) => dma,
        Err((err, _, _)) => panic!("{err:?}"),
    };
    let (_, dma) = dma.wait();
    let _ = dma.into_dacc().release();
    stage(5);

    let mut ssc = Ssc::new(
        p.SSC,
        clocks.ssc.into_enabled_clock(),
        SscPins {
            clock: pins.pa16.into_peripheral_function_a(io),
            transmit: pins.pa17.into_peripheral_function_a(io),
            receive: pins.pa18.into_peripheral_function_a(io),
        },
        100.kHz(),
        16,
        true,
    )
    .unwrap();
    nb::block!(ssc.send(0xa596)).unwrap();
    assert_eq!(nb::block!(ssc.read()).unwrap(), 0xa596);
    stage(6);

    let mut crc = Crc::new(p.CRCCU, clocks.crccu.into_enabled_clock());
    let data = [0x5a; 513];
    // Compare the raw hardware remainder with the LSB-first IEEE polynomial.
    let mut expected = u32::MAX;
    for byte in data {
        expected ^= u32::from(byte);
        for _ in 0..8 {
            expected = (expected >> 1) ^ (0xedb8_8320 * (expected & 1));
        }
    }
    assert_eq!(
        crc.checksum(Polynomial::Ieee8023, &data).unwrap(),
        expected.reverse_bits()
    );
    stage(7);

    let id = ChipId::new(p.CHIPID);
    assert!(matches!(id.model(), Some(Model::AtSam4sd32c)));
    let reset_status = ResetController::new(p.RSTC).status();
    assert!(!reset_status.reset_in_progress);
    let mut backup = BackupRegisters::new(p.GPBR);
    let saved = backup.read(7).unwrap();
    assert!(backup.write(7, !saved));
    let actual = backup.read(7);
    assert!(backup.write(7, saved));
    assert_eq!(actual, Some(!saved));
    assert_eq!(backup.read(7), Some(saved));
    stage(8);

    let mut cache = Cache::new(p.CMCC);
    // No DMA is active and the test only accesses SRAM and peripheral registers.
    unsafe { cache.enable() };
    assert!(cache.is_enabled());
    cache.start_monitor(MonitorEvent::DataHits);
    // SRAM execution can leave the cache idle. Read the same flash line
    // repeatedly to exercise the cache without programming the flash.
    for _ in 0..64 {
        unsafe { core::ptr::read_volatile(0x0040_0000 as *const u32) };
    }
    assert!(cache.event_count() > 0);
    cache.stop_monitor();
    cache.disable();
    assert!(!cache.is_enabled());
    stage(9);

    let pins_before = p.SUPC.wuir.read().bits();
    let mode_before = p.SUPC.wumr.read().bits();
    let mut supply = SupplyController::new(p.SUPC);
    supply.set_wake_pin(0, Some(WakeLevel::High)).unwrap();
    supply.set_alarm_wakeup(true, false);
    supply.set_debounce(Debounce::Cycles32);
    let supc = supply.release();
    let pins_after = supc.wuir.read().bits();
    let mode_after = supc.wumr.read().bits();
    supc.wuir.write(|w| unsafe { w.bits(pins_before) });
    supc.wumr.write(|w| unsafe { w.bits(mode_before) });
    assert_eq!(pins_after & 0x0001_0001, 0x0001_0001);
    assert_eq!(mode_after & 0x700c, 0x2008);
    stage(10);
    loop {
        cortex_m::asm::wfi();
    }
}
