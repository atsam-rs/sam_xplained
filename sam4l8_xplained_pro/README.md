# SAM4L8 Xplained Pro

This bring-up example targets the ATSAM4LC8C. **Untested on hardware.**
It starts the board’s 12 MHz crystal, blinks the active-low LED0 on PC07,
and echoes bytes over USART1 through the EDBG virtual COM port on PC26
(RX) and PC27 (TX). The example selects the
[`atsam4lc8c` feature of the main atsam4-hal crate](https://github.com/atsam-rs/atsam4-hal/tree/sam4lc8c-main-crate).

From this directory, build the example.

```sh
rustup target add thumbv7em-none-eabi
cargo build --example bringup
```

Connect DEBUG USB to program the ELF over SWD via the onboard EDBG.
With OpenOCD and the board configuration installed, run the following
from this directory.

```sh
openocd -f board/atmel_sam4l8_xplained_pro.cfg \
  -c "program target/thumbv7em-none-eabi/debug/examples/bringup verify reset exit"
```

For hardware qualification, open the EDBG serial port at 115200 baud, 8N1,
with local echo disabled. Reset the board. LED0 should change state every
half-second, and the port should print a startup banner. Send a short
string over the serial port and confirm that every byte returns unchanged.
[Board user guide](https://ww1.microchip.com/downloads/en/DeviceDoc/Atmel-42103-SAM4L8-Xplained-Pro_User-Guide.pdf)
