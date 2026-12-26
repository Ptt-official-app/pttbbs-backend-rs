use std::io::{Read, Seek, SeekFrom, Write};

use super::configutil::CONFIG;
use crate::configutil::{ConfigValue, Viper};
use crate::gocompat::error::Result;
use crate::gocompat::time::load_location;
use crate::gocompat::{Error, GoString, Time};
use crate::types::rune::read_big5_tables;
use crate::{config_vars, go_newtype, load_config};

pub const ERR_BYTES_TOO_LARGE: Error = Error::new("bytes too large");

const CONFIG_PREFIX: &str = "go-pttbbs:types";

go_newtype! {
    /// Unix time in seconds.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Time4(pub i32);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Pid_t(pub i32);
}

config_vars! {
    TIME_LOCATION: String = "Asia/Taipei".into();
    IS_ALLOW_CROSSDOMAIN: bool = true;
    DEFAULT_PID_MAX: Pid_t = Pid_t(10_000_000);
    BIG5_TO_UTF8: String = "../docs/etc/uao250-b2u.big5.txt".into();
    UTF8_TO_BIG5: String = "../docs/etc/uao250-u2b.big5.txt".into();
    AMBCJK: String = "../docs/etc/ambcjk.big5.txt".into();
    IS_ALL_GUEST: bool = false;
}

impl ConfigValue for Pid_t {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        viper.get_int(prefix, idx).map(|value| Pid_t(value as i32))
    }
}

/// Go also keeps its own copy of the Big5 tables. The backend never uses it, so only its errors are
/// kept: a config that Go refuses to start with is refused here.
pub fn init_config() -> Result<()> {
    load_config!(CONFIG, CONFIG_PREFIX =>
        TIME_LOCATION,
        DEFAULT_PID_MAX,
        IS_ALLOW_CROSSDOMAIN,
        BIG5_TO_UTF8,
        UTF8_TO_BIG5,
        AMBCJK,
        IS_ALL_GUEST,
    );
    load_location(&TIME_LOCATION.get())?;
    read_big5_tables(&BIG5_TO_UTF8.get(), &UTF8_TO_BIG5.get())?;
    Ok(())
}

pub fn now_ts() -> Time4 {
    Time4(Time::now().unix() as i32)
}

impl Time4 {
    /// `01/02/2006 15:04:05` in `TIME_LOCATION`.
    pub fn cdatelite(self) -> String {
        // `init_config` has refused every other location.
        let location = load_location(&TIME_LOCATION.get()).expect("the location was checked");
        Time::from_unix(i64::from(self.0), 0)
            .in_location(location)
            .format_date_time()
    }
}

/// The bytes before the first `\0`.
pub fn cstr_to_bytes(cstr: &[u8]) -> &[u8] {
    let end = cstr.iter().position(|c| *c == 0).unwrap_or(cstr.len());
    &cstr[..end]
}

pub fn cstr_to_string(cstr: &[u8]) -> GoString {
    cstr_to_bytes(cstr).into()
}

/// Reads a record of `size` bytes and returns the first `N`, its little-endian fields. The rest
/// is the padding that C and Go have at the end of the struct.
pub fn bin_read<const N: usize>(file: &mut (impl Read + Seek), size: usize) -> Result<[u8; N]> {
    if N > size {
        return Err(ERR_BYTES_TOO_LARGE);
    }
    let fields = read_full(file)?;
    // Go seeks over the padding, so a file that ends within it is accepted.
    file.seek(SeekFrom::Current((size - N) as i64))
        .map_err(Error::from_display)?;
    Ok(fields)
}

/// `binary.Read` for `N` bytes, with the error texts of Go.
pub fn read_full<const N: usize>(file: &mut impl Read) -> Result<[u8; N]> {
    let mut data = [0; N];
    let mut filled = 0;
    while filled < N {
        match file
            .read(&mut data[filled..])
            .map_err(Error::from_display)?
        {
            0 if filled == 0 => return Err(Error::new("EOF")),
            0 => return Err(Error::new("unexpected EOF")),
            n => filled += n,
        }
    }
    Ok(data)
}

/// Writes the little-endian fields and pads them with zeros to `size` bytes.
pub fn bin_write(file: &mut impl Write, fields: &[u8], size: usize) -> Result<()> {
    if fields.len() > size {
        return Err(ERR_BYTES_TOO_LARGE);
    }
    let mut record = fields.to_vec();
    record.resize(size, 0);
    file.write_all(&record).map_err(Error::from_display)
}
