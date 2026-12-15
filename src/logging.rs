use crate::error::Result;
use std::{fs::OpenOptions, io::Write, path::PathBuf, sync::LazyLock};

static LOG_DIR: LazyLock<PathBuf> = LazyLock::new(log_file);

pub struct OrinfarData {
    /// Whether they have opened Orinfar before on this machine
    pub has_opened: bool,
}

/// # Returns
/// - On a success, a `OrinfarData` structure containing data about the user's Orinfar use
pub fn setup_logging_and_data() -> Result<OrinfarData> {
    // This could fail if the dir already exists, so we don't care if this fails
    if let Err(err) = std::fs::create_dir(log_dir())
        && err.to_string() != "File exists (os error 17)"
    {
        return Err(err.into());
    }
    std::fs::File::create(log_file())?;
    let data_path = data_file();
    if !data_path.exists() {
        std::fs::File::create(&data_path)?;
    }

    let data = std::fs::read_to_string(&data_path)?;

    let mut has_opened = false;
    data.lines().for_each(|l| {
        let Some((k, v)) = l.split_once(':') else {
            panic!("Invalid Data File");
        };

        has_opened |= ("has_opened", "true") == (k.trim(), v.trim());
    });

    Ok(OrinfarData { has_opened })
}

/// Environment variable that overrides the directory holding the `log` and `data` files.
pub const LOG_DIR_ENV: &str = "VI_RUST_LOG_DIR";

/// PS5 default log directory (used when `VI_RUST_LOG_DIR` is unset); its parent must exist.
#[cfg(target_vendor = "sie")]
const PS5_LOG_DIR: &str = "/data/pseudobsd/tmp/vi-rust";

/// The directory holding the `log` and `data` files.
///
/// `VI_RUST_LOG_DIR` (when set and non-empty) wins. Otherwise the xdg state home under the prefix
/// `orinfar` (the upstream default). When neither `HOME` nor `XDG_STATE_HOME` gives a state home,
/// falls back to `vi-rust` under the system temp dir instead of panicking.
pub fn log_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(LOG_DIR_ENV).filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }

    // PS5: no HOME and no xdg state home on the console; PseudoBSD's prefix has `tmp/`
    // (docs/pseudobsd.md in psshd). The directory is created below like any other default.
    #[cfg(target_vendor = "sie")]
    return PathBuf::from(PS5_LOG_DIR);

    #[cfg(not(target_vendor = "sie"))]
    xdg::BaseDirectories::with_prefix("orinfar")
        .get_state_home()
        .unwrap_or_else(|| std::env::temp_dir().join("vi-rust"))
}

pub fn log_file() -> PathBuf {
    log_dir().join("log")
}

pub fn data_file() -> PathBuf {
    log_dir().join("data")
}

pub fn log(contents: &impl ToString) {
    let mut file = OpenOptions::new()
        .append(true)
        .open(LazyLock::force(&LOG_DIR))
        .expect("unable to open file");

    // append data to the file
    file.write_all(format!("{}\n", contents.to_string()).as_bytes())
        .expect("unable to append data");
}

pub fn write_data(key: &impl ToString, value: &impl ToString) {
    let mut file = OpenOptions::new()
        .append(true)
        .open(data_file())
        .expect("unable to open file");

    // append data to the file
    file.write_all(format!("{}:{}\n", key.to_string(), value.to_string()).as_bytes())
        .expect("unable to append data");
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => {{
        use $crate::DEBUG;
        if *DEBUG.get().unwrap() {
            $crate::logging::log(&format!($($arg)*))
        }
    }};
}
