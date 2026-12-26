//! The expected types are those of `loadMimeGlobsFile` and `loadMimeFile` in Go 1.26.

use super::mime::Types;

#[test]
fn the_globs_of_the_system_add_types() {
    let mut types = Types::builtin();
    types.add_globs(
        "# a comment\n#:text/x:*.comment\n\
         50:text/x-Python:*.py\n50:application/x-Other:*.py\n50:application/x-C:*.C\n\
         50:application/x-js:*.js\n50:text/x-short:*.\n50:text/x-name:makefile\n\
         50:text/x-glob:*.a[bc]\n:text/x-weight:*.weight\n50:text/x more:*.space\n\
         50:application/x-tar:*.tar.gz:cs\n50\n",
    );
    for (extension, expected) in [
        (".py", Some("text/x-python; charset=utf-8")),
        (".PY", Some("text/x-python; charset=utf-8")),
        (".C", Some("application/x-C")),
        (".c", Some("application/x-C")),
        (".js", Some("text/javascript; charset=utf-8")),
        (".tar.gz", Some("application/x-tar")),
        (".comment", None),
        (".", None),
        (".ab", None),
        (".weight", None),
        (".space", None),
    ] {
        assert_eq!(types.get(extension), expected, "{extension}");
    }
}

/// Unlike the globs, a list replaces the types that are known.
#[test]
fn the_lists_of_the_system_replace_types() {
    let mut types = Types::builtin();
    types.add_list(
        "# a comment\napplication/x-js js Mjs # comment\ntext/x-python\tpy pyw\n\
         text/x-none\n\napplication/x-b css\n",
    );
    for (extension, expected) in [
        (".js", Some("application/x-js")),
        (".mjs", Some("text/javascript; charset=utf-8")),
        (".Mjs", Some("application/x-js")),
        (".pyw", Some("text/x-python; charset=utf-8")),
        (".css", Some("application/x-b")),
        (".comment", None),
        (".png", Some("image/png")),
    ] {
        assert_eq!(types.get(extension), expected, "{extension}");
    }
}
