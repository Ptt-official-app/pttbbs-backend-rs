use super::language::{Tag, parse_locales};
use super::oidc::*;

#[test]
fn the_code_verifier_must_match_the_challenge() {
    // RFC 7636, appendix B.
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    let verify = |challenge: &str, method: &str| {
        let challenge = CodeChallenge {
            challenge: challenge.into(),
            method: method.into(),
        };
        verify_code_challenge(Some(&challenge), verifier)
    };
    assert!(verify(challenge, "S256"));
    assert!(!verify(verifier, "S256"));
    assert!(verify(verifier, "plain"));
    assert!(verify(verifier, ""));
    assert!(!verify(verifier, "s256"));
    assert!(!verify_code_challenge(None, verifier));
}

#[test]
fn locales_that_cannot_be_parsed_are_left_out() {
    let tags = parse_locales("zh-tw  und x en".split(' '));
    let expected = ["zh-TW", "en"].map(|tag| Tag::parse(tag).unwrap());
    assert_eq!(&tags[..], expected);
}
