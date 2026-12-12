use core::fmt::{self, Write};

struct DebugWriter;

impl Write for DebugWriter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            crate::debug_log_byte(byte);
        }

        Ok(())
    }
}

pub fn print(args: fmt::Arguments<'_>) {
    DebugWriter.write_fmt(args).unwrap();
}
