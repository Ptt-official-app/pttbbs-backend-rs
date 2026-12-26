use super::main_init::*;
use crate::testutil::serial;
use crate::{boardd, configutil, db, dbcs, go_test, mand, pttbbs, queue, schema, types};

/// Puts the config back when it is dropped. The caller holds `serial()`.
struct AllConfigs;

impl Drop for AllConfigs {
    fn drop(&mut self) {
        types::reset_config_vars();
        db::reset_config_vars();
        schema::reset_config_vars();
        pttbbs::api::reset_config_vars();
        pttbbs::types::reset_config_vars();
        queue::reset_config_vars();
        boardd::reset_config_vars();
        mand::reset_config_vars();
        dbcs::reset_config_vars();
        configutil::CONFIG.replace(None);
        pttbbs::configutil::CONFIG.replace(None);
    }
}

#[test]
fn test_init_all_config() {
    let t = go_test!("Test_initAllConfig");
    let _serial = serial();
    let _configs = AllConfigs;

    let tests = [
        ("testcase/test.ini", Some("test.dev")),
        ("testcase/non-exists.ini", None),
        ("testcase/non-exists", None),
    ];
    for (filename, want_http_host) in tests {
        t.run("", || {
            let got = init_all_config(filename).map(|()| types::HTTP_HOST.get());
            assert_eq!(got.ok().as_deref(), want_http_host);
        });
    }
}

#[test]
fn test_init_main() {
    let t = go_test!("Test_initMain");
    let _serial = serial();
    let _configs = AllConfigs;

    t.run_async("", async {
        let error = init_main(DEFAULT_INI).await.unwrap_err().to_string();
        assert!(error.contains("\"config\" Not Found"), "{error}");
    });
}

const CONFIG_OF_EVERY_PACKAGE: &str = "
[pttbbs-backend:types]
HTTP_HOST = :1
METRICS_HOST = :2
IS_ALL_GUEST = true
BIG5_TO_UTF8 = docs/etc/uao250-b2u.big5.txt
UTF8_TO_BIG5 = docs/etc/uao250-u2b.big5.txt
AMBCJK = docs/etc/ambcjk.big5.txt
[pttbbs-backend:db]
TIMEOUT_MILLI_TS = 3
[pttbbs-backend:schema]
MONGO_DBNAME = four
[pttbbs-backend:queue]
WORKER_NUM = 5
QUEUE_SIZE = 6
[pttbbs-backend:boardd]
GRPC_HOST = seven:7
[pttbbs-backend:mand]
GRPC_HOST = eight:8
[pttbbs-backend:dbcs]
COMMENT_STEP_DIFF_NANO_TS = 9
[go-pttbbs:api]
JWT_ISSUER = ten
[go-pttbbs:types]
DEFAULT_PID_MAX = 11
BIG5_TO_UTF8 = docs/etc/uao250-b2u.big5.txt
UTF8_TO_BIG5 = docs/etc/uao250-u2b.big5.txt
AMBCJK = docs/etc/ambcjk.big5.txt
";

#[test]
fn every_package_reads_its_config() {
    let _serial = serial();
    let _configs = AllConfigs;
    // The program only looks for its config below some directories.
    let file = format!("target/config-of-every-package-{}.ini", std::process::id());
    std::fs::create_dir_all("target").unwrap();
    std::fs::write(&file, CONFIG_OF_EVERY_PACKAGE).unwrap();
    let result = init_all_config(&file);
    std::fs::remove_file(&file).unwrap();
    result.unwrap();

    assert_eq!(types::HTTP_HOST.get(), ":1");
    assert_eq!(types::METRICS_HOST.get(), ":2");
    assert!(types::IS_ALL_GUEST.get());
    assert_eq!(db::TIMEOUT_MILLI_TS.get().0, 3);
    assert_eq!(schema::MONGO_DBNAME.get(), "four");
    assert_eq!((queue::WORKER_NUM.get(), queue::QUEUE_SIZE.get()), (5, 6));
    assert_eq!(boardd::GRPC_HOST.get(), "seven:7");
    assert_eq!(mand::GRPC_HOST.get(), "eight:8");
    assert_eq!(dbcs::COMMENT_STEP_DIFF_NANO_TS.get(), types::NanoTS(9));
    assert_eq!(pttbbs::api::JWT_ISSUER.get(), "ten");
    assert_eq!(pttbbs::types::DEFAULT_PID_MAX.get().0, 11);
}

fn parse(args: &[&str]) -> Result<String, String> {
    parse_ini_flag(args.iter().map(|arg| arg.to_string())).map_err(|e| e.to_string())
}

#[test]
fn the_ini_flag_is_read_like_go() {
    let cases: [(&[&str], Result<&str, &str>); 10] = [
        (&[], Ok("config.ini")),
        (&["-ini", "a.ini"], Ok("a.ini")),
        (&["--ini", "a.ini"], Ok("a.ini")),
        (&["-ini=a.ini"], Ok("a.ini")),
        (&["-ini=a.ini", "-ini", "b.ini"], Ok("b.ini")),
        (&["other", "-ini", "a.ini"], Ok("config.ini")),
        (&["--", "-ini", "a.ini"], Ok("config.ini")),
        (&["-ini"], Err("flag needs an argument: -ini")),
        (&["-port", "1"], Err("flag provided but not defined: -port")),
        (&["---ini"], Err("bad flag syntax: ---ini")),
    ];
    for (args, expected) in cases {
        let expected = expected.map(str::to_string).map_err(str::to_string);
        assert_eq!(parse(args), expected, "{args:?}");
    }
}

#[test]
fn several_flags_are_read_in_any_order() {
    let parse = |args: &[&str]| {
        let flags = [("ini", "config.ini"), ("brdname", ""), ("path", "")];
        parse_flags(flags, args.iter().map(|arg| arg.to_string())).map_err(|e| e.to_string())
    };
    let values = |values: [&str; 3]| Ok(values.map(str::to_string));
    assert_eq!(parse(&[]), values(["config.ini", "", ""]));
    assert_eq!(
        parse(&["-path", "D1/a=b", "--brdname=WhoAmI", "-ini", "a.ini"]),
        values(["a.ini", "WhoAmI", "D1/a=b"])
    );
    // The next argument is the value even if it looks like a flag.
    assert_eq!(
        parse(&["-brdname", "-path", "a"]),
        values(["config.ini", "-path", ""])
    );
    assert_eq!(
        parse(&["-brdname", "WhoAmI", "-path"]),
        Err("flag needs an argument: -path".to_string())
    );
    assert_eq!(
        parse(&["-file", "a"]),
        Err("flag provided but not defined: -file".to_string())
    );
}

#[test]
fn help_is_requested_like_in_go() {
    let parse = |flags: [(&str, &str); 1], args: &[&str]| {
        parse_flags(flags, args.iter().map(|arg| arg.to_string())).map(|[value]| value)
    };
    let ini = [("ini", "config.ini")];
    for args in [
        &["-h"][..],
        &["-help"],
        &["--help"],
        &["-h=1"],
        &["-h", "-other"],
        &["-ini", "a.ini", "-h"],
    ] {
        assert_eq!(parse(ini, args), Err(ERR_HELP), "{args:?}");
    }

    let undefined = parse(ini, &["-other", "-h"]).unwrap_err().to_string();
    assert_eq!(undefined, "flag provided but not defined: -other");
    assert_eq!(parse(ini, &["-ini", "-h"]).unwrap(), "-h");
    assert_eq!(parse(ini, &["a", "-h"]).unwrap(), "config.ini");
    assert_eq!(parse([("h", "")], &["-h", "a"]).unwrap(), "a");
}
