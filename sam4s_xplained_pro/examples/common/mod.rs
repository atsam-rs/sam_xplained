use sam4s_xplained_pro::hal::{
    clock::{ClockController, MainClock, SlowClock},
    pac,
    watchdog::{Watchdog, WatchdogDisable},
};

pub fn clocks(
    pmc: pac::PMC,
    supc: &pac::SUPC,
    efc0: &pac::EFC0,
    efc1: &pac::EFC1,
) -> ClockController {
    ClockController::new(
        pmc,
        supc,
        efc0,
        efc1,
        MainClock::Crystal12MhzMck60Mhz,
        SlowClock::RcOscillator32Khz,
    )
}

pub fn disable_watchdog(wdt: pac::WDT) {
    Watchdog::new(wdt).disable();
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        cortex_m::asm::wfi();
    }
}
