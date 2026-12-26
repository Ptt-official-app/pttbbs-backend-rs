use crate::gocompat::{Slice, Time};
use crate::{go_newtype, go_struct};

// The Go version has these types too, because go-zkid-verifier needs an additional library to
// compile.

go_newtype! {
    /// from: https://github.com/privacy-ethereum/go-zkid-verifier/blob/main/smtroot/smtroot.go
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SmtRootIssuerID(pub isize);
}

/// from: https://github.com/privacy-ethereum/go-zkid-verifier/blob/main/linkverify/linkverify.go
pub type PublicSignals = VerifierPublicSignals;

go_struct! {
    /// The outcome of the proof-vs-trusted-root comparison.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SmtRootOutcome {
        pub issuer: SmtRootIssuerID => Issuer json: "-";
        pub issuer_name: String => IssuerName json: "issuer";
        pub matches: bool => Match json: "match";
        pub expected: String => Expected json: "expected";
        pub observed: String => Observed json: "observed";
        pub trust_source: String => TrustSource json: "trust_source,omitempty";
        pub trusted_at: Time => TrustedAt json: "trusted_at,omitempty";
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct IssuerModulusOutcome {
        pub issuer: SmtRootIssuerID => Issuer json: "-";
        pub issuer_name: String => IssuerName json: "issuer";
        pub matches: bool => Match json: "match";
        pub expected_sha256: String => ExpectedSHA256 json: "expected_sha256";
        pub trust_source: String => TrustSource json: "trust_source,omitempty";
        pub trusted_at: Time => TrustedAt json: "trusted_at,omitempty";
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AppIDOutcome {
        pub matches: bool => Match json: "match";
        pub expected: String => Expected json: "expected";
        pub observed: String => Observed json: "observed";
    }

    /// Whether the per-session challenge in the device-sig
    /// proof matches the value the verifier issued for this challenge.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ChallengeOutcome {
        pub matches: bool => Match json: "match";
        pub expected: String => Expected json: "expected";
        pub observed: String => Observed json: "observed";
    }

    /// from: https://github.com/privacy-ethereum/go-zkid-verifier/blob/main/verifier/verifier.go
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct VerifierPublicSignals {
        pub cert_chain: Slice<String> => CertChain json: "cert_chain";
        pub user_sig: Slice<String> => UserSig json: "user_sig";
    }

    /// from: https://github.com/privacy-ethereum/go-zkid-verifier/blob/main/verifier/public_inputs.go
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct VerifierParsedInputs {
        pub pk_commit: String => PkCommit json: "pk_commit";
        pub nullifier: String => Nullifier json: "nullifier";
        pub app_id: String => AppID json: "app_id";
        pub app_id_packed: String => AppIDPacked json: "app_id_packed";
        pub challenge: String => Challenge json: "challenge";
        pub issuer_rsa_modulus: Slice<String> => IssuerRSAModulus json: "issuer_rsa_modulus";
        pub smt_root: String => SmtRoot json: "smt_root";
    }

    /// from: https://github.com/privacy-ethereum/go-zkid-verifier/blob/main/httpapi/dto.go
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct VerifyResponse {
        // VerifySuccessResponse
        pub verified: bool => Verified json: "verified";
        pub nullifier: String => Nullifier json: "nullifier,omitempty";
        pub id_verified: bool => IDVerified json: "id_verified,omitzero";
        pub persisted: bool => Persisted json: "persisted,omitzero";
        pub public_signals: Option<PublicSignals> => PublicSignals
            json: "public_signals,omitempty";
        pub parsed_inputs: Option<VerifierParsedInputs> => ParsedInputs
            json: "parsed_inputs,omitempty";
        pub smt_root: Option<SmtRootOutcome> => SmtRoot json: "smt_root,omitempty";
        pub issuer_modulus: Option<IssuerModulusOutcome> => IssuerModulus
            json: "issuer_modulus,omitempty";
        pub app_id: Option<AppIDOutcome> => AppID json: "app_id,omitempty";
        pub challenge: Option<ChallengeOutcome> => Challenge json: "challenge,omitempty";

        // VerifyFailResponse
        pub reason: String => Reason json: "reason,omitempty";
    }
}
