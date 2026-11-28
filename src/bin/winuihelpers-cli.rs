use std::ffi::CStr;
use std::io::{self, Write};
use std::process::ExitCode;
use winuihelpers::ffi::*;

const HELP: &str = "Usage: winuihelpers-cli windows-info | window-info HWND | apps-dark | accent | scale VALUE DPI\n       winuihelpers-cli --help | --version";

fn run(args: &[String]) -> Result<(), (u8, String)> {
    let result = match args {
        [] => {
            println!("{HELP}");
            return Ok(());
        }
        [name] if name == "--help" || name == "-h" => {
            println!("{HELP}");
            return Ok(());
        }
        [name] if name == "--version" => {
            println!(env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        [name] if name == "windows-info" => wh_windows_info_json(),
        [name, hwnd] if name == "window-info" => {
            let h: u64 = match hwnd.strip_prefix("0x").or_else(|| hwnd.strip_prefix("0X")) {
                Some(hex) => u64::from_str_radix(hex, 16),
                None => hwnd.parse(),
            }
            .map_err(|_| {
                (
                    2,
                    "HWND must be a decimal or hexadecimal window handle.".into(),
                )
            })?;
            wh_window_info_json(h)
        }
        [name, value, dpi] if name == "scale" => {
            let v: i32 = value
                .parse()
                .map_err(|_| (2, "VALUE must be a signed 32-bit integer.".into()))?;
            let d: u32 = dpi
                .parse()
                .map_err(|_| (2, "DPI must be a positive 32-bit integer.".into()))?;
            if d == 0 {
                return Err((2, "DPI must be positive.".into()));
            }
            println!("{{\"pixels\":{}}}", wh_scale_px(v, d));
            return Ok(());
        }
        [name] if name == "apps-dark" || name == "accent" => {
            let value = if name == "apps-dark" {
                wh_apps_dark_mode() as u32
            } else {
                wh_accent_color()
            };
            let code = wh_last_error_code();
            if code != 0 {
                let message = unsafe { CStr::from_ptr(wh_last_error()) }.to_string_lossy();
                return Err((1, format!("Error {code}: {message}")));
            }
            if name == "apps-dark" {
                println!("{{\"dark\":{}}}", value != 0);
            } else {
                println!(
                    "{{\"accent_argb\":{value},\"accent\":\"#{:06X}\"}}",
                    value & 0x00ff_ffff
                );
            }
            return Ok(());
        }
        _ => return Err((2, format!("Unknown command or invalid arguments.\n{HELP}"))),
    };
    if result.is_null() {
        let message = unsafe { CStr::from_ptr(wh_last_error()) }
            .to_string_lossy()
            .into_owned();
        return Err((1, format!("Error {}: {message}", wh_last_error_code())));
    }
    // The library owns this NUL-terminated UTF-8 string until its matching free call.
    let bytes = unsafe { CStr::from_ptr(result) }.to_bytes();
    let output = (|| {
        let mut out = io::stdout().lock();
        out.write_all(bytes)?;
        out.write_all(b"\n")?;
        out.flush()
    })();
    wh_free_string(result);
    output.map_err(|e| (1, e.to_string()))
}

fn main() -> ExitCode {
    let args: Option<Vec<String>> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().ok())
        .collect();
    match args
        .ok_or((2, "Arguments must be valid Unicode.".into()))
        .and_then(|args| run(&args))
    {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}
