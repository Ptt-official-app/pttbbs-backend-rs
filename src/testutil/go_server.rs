//! The Go version of the OpenID provider and of the zk proxy, on the databases of this run.
//! `scripts/check.sh` builds it from `tools/oidcop/serve_test.go`.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use super::mongo_dbname;

/// `types.ZK_RESPONSE_HEADER_TIMEOUT_TS` of the server.
pub const ZK_TIMEOUT_SECONDS: isize = 1;

/// Stops when it is dropped.
pub struct GoServer {
    server: Child,
    /// `host:port` of the provider.
    pub op: String,
    pub zk: String,
    pub zk_link_verify: String,
    pub signing_key_file: PathBuf,
}

impl GoServer {
    pub fn start(zk_prefix: &str) -> Self {
        let binary = std::env::var("GO_OIDCOP_TEST").expect(
            "GO_OIDCOP_TEST is not set: run the feature go-compat through scripts/check.sh",
        );
        let signing_key_file = std::env::temp_dir().join(format!("{}-op.pem", mongo_dbname()));
        std::fs::write(&signing_key_file, SIGNING_KEY).unwrap();
        let mut server = Command::new(binary)
            .args(["-test.run", "^TestRustServe$", "-test.timeout", "10m"])
            .env("TZ", "UTC")
            .env("RUST_SIGNING_KEY_FILE", &signing_key_file)
            .env("RUST_ZK_PREFIX", zk_prefix)
            .env("RUST_ZK_TIMEOUT", ZK_TIMEOUT_SECONDS.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let output = BufReader::new(server.stdout.take().unwrap());
        let mut log = String::new();
        let addresses = output.lines().find_map(|line| {
            let line = line.unwrap();
            log.push_str(&line);
            log.push('\n');
            line.strip_prefix("SERVING ").map(str::to_string)
        });
        let addresses = addresses.unwrap_or_else(|| panic!("the Go server did not start: {log}"));
        let [op, zk, zk_link_verify] = serde_json::from_str(&addresses).unwrap();
        GoServer {
            server,
            op,
            zk,
            zk_link_verify,
            signing_key_file,
        }
    }
}

impl Drop for GoServer {
    fn drop(&mut self) {
        self.server.kill().unwrap();
        self.server.wait().unwrap();
        std::fs::remove_file(&self.signing_key_file).unwrap();
    }
}

/// The key made of 32 bytes `*`, which signs nothing outside of tests.
const SIGNING_KEY: &str = "-----BEGIN PRIVATE KEY-----
MC4CAQAwBQYDK2VwBCIEICoqKioqKioqKioqKioqKioqKioqKioqKioqKioqKioq
-----END PRIVATE KEY-----
";
