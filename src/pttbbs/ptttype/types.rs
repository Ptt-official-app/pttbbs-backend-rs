use super::consts::{BTLEN, FNLEN, IDLEN, MAX_BOARD};
use crate::go_newtype;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::strconv::{atoi, parse_uint};
use crate::pttbbs::types::{Time4, cstr_to_bytes, cstr_to_string};

pub type BoardID_t = [u8; IDLEN + 1];
pub type BoardTitle_t = [u8; BTLEN + 1];

go_newtype! {
    /// A board number, starting from 1.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Bid(pub i32) with Bid::string;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct SortIdx(pub isize);
}

impl Bid {
    pub fn is_valid(self) -> bool {
        (1..=MAX_BOARD).contains(&self.0)
    }

    pub fn string(&self) -> String {
        self.0.to_string()
    }
}

/// Go's `copy(dst[:], src)` into a zeroed array.
pub fn to_fixed<const N: usize>(src: &[u8]) -> [u8; N] {
    let mut dst = [0; N];
    let len = src.len().min(N);
    dst[..len].copy_from_slice(&src[..len]);
    dst
}

/// The name of an article file, `M.1234567890.A.ABC`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filename_t(pub [u8; FNLEN]);

/// An article number packed as type, create time and postfix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aidu(pub u64);

/// The eight characters of an article number that users see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aidc(pub [u8; 8]);

const AIDC_CHARS: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_";

impl Filename_t {
    pub fn new(name: &[u8]) -> Self {
        Filename_t(to_fixed(name))
    }

    pub fn create_time(&self) -> Result<Time4> {
        let digits = crate::gocompat::gostring::decode_utf8(&self.0[2..12]);
        let seconds = atoi(&digits).map_err(Error::from_display)?;
        Ok(Time4(seconds as i32))
    }

    pub fn to_aidu(&self) -> Aidu {
        let name = &self.0;
        if name[1] != b'.' || name[12] != b'.' || name[14] != b'.' {
            return Aidu(0);
        }
        let postfix = crate::gocompat::gostring::decode_utf8(&name[15..18]);
        let Ok(postfix) = parse_uint(&postfix, 16, 12) else {
            return Aidu(0);
        };
        let record_type = u64::from(name[0] != b'M');
        let create_time = self.create_time().unwrap_or_default().0 as u64;
        Aidu(
            (record_type << 44)
                .wrapping_add(create_time << 12)
                .wrapping_add(postfix),
        )
    }

    pub fn string(&self) -> String {
        cstr_to_string(&self.0).to_text()
    }
}

impl Aidu {
    pub fn to_fn(self) -> Filename_t {
        let record_type = if (self.0 >> 44) & 0xf == 0 { 'M' } else { 'G' };
        let create_time = (self.0 >> 12) as i32;
        let postfix = self.0 & 0xfff;
        Filename_t::new(format!("{record_type}.{create_time}.A.{postfix:03X}").as_bytes())
    }

    pub fn to_aidc(self) -> Aidc {
        let mut aidc = [0; 8];
        let mut rest = self.0;
        for c in aidc.iter_mut().rev() {
            *c = AIDC_CHARS[(rest & 0x3f) as usize];
            rest >>= 6;
        }
        Aidc(aidc)
    }
}

impl Aidc {
    /// Panics on a non-ASCII character, as Go does: it ends as the same status 500.
    pub fn to_aidu(self) -> Aidu {
        let mut aidu = 0;
        for c in cstr_to_bytes(&self.0) {
            if *c == b'@' {
                break;
            }
            assert!(c.is_ascii(), "index out of range [{c}] with length 128");
            let value = AIDC_CHARS.iter().position(|each| each == c);
            aidu = aidu << 6 | value.unwrap_or_default() as u64;
        }
        Aidu(aidu)
    }
}

/// `RealTitle`: the title without the class and the type symbol.
pub fn real_title(title: &BoardTitle_t) -> &[u8] {
    cstr_to_bytes(&title[7..41])
}
