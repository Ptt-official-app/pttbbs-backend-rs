use super::*;
use crate::go_test;
use crate::gocompat::Slice;

fn list(items: &[&str]) -> Slice<String> {
    items.iter().map(|item| item.to_string()).collect()
}

#[test]
fn test_set_list_string_config() {
    let t = go_test!("TestSetListStringConfig");

    struct Case {
        name: &'static str,
        /// None: the key is not set.
        value: Option<&'static str>,
        orig: Slice<String>,
        want: Slice<String>,
    }
    let tests = [
        Case {
            name: "not set keeps orig",
            value: None,
            orig: list(&["*"]),
            want: list(&["*"]),
        },
        Case {
            name: "empty value",
            value: Some(""),
            orig: list(&["*"]),
            want: list(&[]),
        },
        Case {
            name: "single",
            value: Some("a"),
            orig: Slice::nil(),
            want: list(&["a"]),
        },
        Case {
            name: "trims and drops empty items",
            value: Some(" a , ,b,, "),
            orig: Slice::nil(),
            want: list(&["a", "b"]),
        },
        Case {
            name: "only separators",
            value: Some(" , "),
            orig: Slice::nil(),
            want: list(&[]),
        },
    ];
    for tt in tests {
        t.run(tt.name, || {
            let mut viper = Viper::default();
            if let Some(value) = tt.value {
                viper.set("prefix.key", value);
            }
            let config = ConfigSource::new();
            config.replace(Some(viper));

            let got = config.get("prefix", "KEY").unwrap_or(tt.orig);
            assert_eq!(got, tt.want);
        });
    }
}
