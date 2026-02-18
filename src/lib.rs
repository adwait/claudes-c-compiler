#![recursion_limit = "512"]

pub(crate) mod common;
pub(crate) mod frontend;

#[cfg(feature = "charon")]
pub(crate) mod ir {
    pub(crate) mod constants;
    pub(crate) mod reexports {
        pub use super::constants::*;
    }
}

#[cfg(not(feature = "charon"))]
pub(crate) mod ir;

#[cfg(not(feature = "charon"))]
pub(crate) mod passes;

#[cfg(not(feature = "charon"))]
pub mod backend;

#[cfg(not(feature = "charon"))]
pub mod driver;

/// Shared entry point for all compiler binaries. Spawns the real work on a
/// thread with a large stack so deeply recursive C files don't overflow.
#[cfg(not(feature = "charon"))]
pub fn compiler_main() {
    const STACK_SIZE: usize = 64 * 1024 * 1024; // 64 MB
    let builder = std::thread::Builder::new().stack_size(STACK_SIZE);
    let handler = builder.spawn(|| {
        let args: Vec<String> = std::env::args().collect();
        let mut driver = driver::Driver::new();
        if driver.parse_cli_args(&args)? {
            return Ok(());
        }
        if !driver.has_input_files() {
            return Err("no input files".to_string());
        }
        driver.run()
    })
    .expect("failed to spawn main thread");

    match handler.join() {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            eprintln!("ccc: error: {}", e);
            std::process::exit(1);
        }
        Err(e) => {
            if let Some(s) = e.downcast_ref::<&str>() {
                eprintln!("ccc: internal error: {}", s);
            } else if let Some(s) = e.downcast_ref::<String>() {
                eprintln!("ccc: internal error: {}", s);
            } else {
                eprintln!("ccc: internal error (thread panicked)");
            }
            std::process::exit(1);
        }
    }
}

/// Stub for Charon builds: no-op entry point so the crate compiles.
#[cfg(feature = "charon")]
pub fn compiler_main() {}
