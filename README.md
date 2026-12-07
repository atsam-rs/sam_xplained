# sam_xplained

Embedded Rust board support and examples for Microchip/Atmel Xplained Pro development boards.

| Board | Crate | Rust target |
| --- | --- | --- |
| SAM4E Xplained Pro | [`sam4e_xplained_pro`](sam4e_xplained_pro) | `thumbv7em-none-eabihf` |
| SAM4L8 Xplained Pro (draft, hardware untested) | [`sam4l8_xplained_pro`](sam4l8_xplained_pro) | `thumbv7em-none-eabi` |
| SAM4N Xplained Pro | [`sam4n_xplained_pro`](sam4n_xplained_pro) | `thumbv7em-none-eabi` |
| SAM4S Xplained Pro | [`sam4s_xplained_pro`](sam4s_xplained_pro) | `thumbv7em-none-eabi` |

See the board README for example commands, connections, and validation
steps. The [changelog](CHANGELOG.md) lists the prepared crate versions.

## Run examples with OpenOCD

Connect the board and start OpenOCD in a separate terminal. From the
SAM4E, SAM4N, or SAM4S board directory, `cargo re blinky` loads and runs
the LED example through GDB. OpenOCD displays the semihosting output.
The [SAM4L8 README](sam4l8_xplained_pro/README.md) gives the commands
for its `bringup` example.

[OpenOCD and GDB setup](https://dev.to/rubberduck/debugging-rust-arm-cortexm-programs-with-visual-studio-code-336h#setting-up-visual-studio-code)

## Release packages

Run Cargo from each board directory so it picks up that board’s target
configuration. Build the examples before packaging. Add `--features usb`
on SAM4S to include its USB CDC example.

```sh
cargo build --release --examples
cargo package
```
