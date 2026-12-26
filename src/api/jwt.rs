use super::ERR_INVALID_TOKEN;
use crate::gocompat::error::Result;
use crate::gocompat::jwt::Claims;
pub use crate::gocompat::jwt::parse_hmac as parse_jwt;

/// A claim that is missing gives an empty string.
pub fn parse_claim_string(claims: &Claims, idx: &str) -> Result<String> {
    let Some(claim) = claims.get(idx) else {
        return Ok(String::new());
    };
    claim.as_str().map(str::to_string).ok_or(ERR_INVALID_TOKEN)
}

/// A claim that is missing gives 0, and a fraction is cut off.
pub fn parse_claim_int(claims: &Claims, idx: &str) -> Result<isize> {
    let Some(claim) = claims.get(idx) else {
        return Ok(0);
    };
    let number = claim.as_f64().ok_or(ERR_INVALID_TOKEN)?;
    Ok(float_to_int(number))
}

/// `int(number)`. On amd64, Go turns everything out of range into the smallest number, so a token
/// with such an expiration has expired.
fn float_to_int(number: f64) -> isize {
    const LIMIT: f64 = -(isize::MIN as f64);
    if (-LIMIT..LIMIT).contains(&number) {
        number as isize
    } else {
        isize::MIN
    }
}
