use mongodb::bson::Document;
use serde::de::DeserializeOwned;

use crate::gocompat::GoValue;
use crate::gocompat::bson::elements;

/// A package variable of the Go tests in `dbcs`: `dbcs_var::<Bytes>("test0", "testContentAll0")`.
/// The files come from `tools/export-fixtures dbcs`.
pub fn dbcs_var<T: GoValue + Default>(file: &str, name: &str) -> T {
    bson_var(&format!("dbcs/{file}.bson"), name)
}

/// A row of the table of a Go test in `dbcs`.
pub struct DbcsRow {
    prefix: String,
}

impl DbcsRow {
    /// A field of the row, or one of its arguments: `row.get::<isize>("args.idx")`.
    pub fn get<T: GoValue + Default>(&self, field: &str) -> T {
        dbcs_var("tables", &format!("{}{field}", self.prefix))
    }
}

/// The table of a Go test, for those that `tools/dbcs/gen` lists.
pub fn dbcs_table(test: &str) -> Vec<DbcsRow> {
    let n_rows: isize = dbcs_var("tables", test);
    (0..n_rows)
        .map(|idx| DbcsRow {
            prefix: format!("{test}/{idx}/"),
        })
        .collect()
}

/// A package variable of the Go tests in `schema`, from `tools/export-fixtures schema`.
pub fn schema_var<T: GoValue + Default>(name: &str) -> T {
    bson_var("schema/testcases.bson", name)
}

/// A package variable of the Go tests in `api`, from `tools/export-fixtures api`.
pub fn api_var<T: GoValue + Default>(name: &str) -> T {
    bson_var("api/testcases.bson", name)
}

/// An entry of a file in `tests/fixtures` that is one BSON document.
pub fn bson_var<T: GoValue + Default>(file: &str, name: &str) -> T {
    let path = format!("tests/fixtures/{file}");
    let document = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (_, value) = elements(&document)
        .unwrap()
        .map(Result::unwrap)
        .find(|(key, _)| key == name)
        .unwrap_or_else(|| panic!("{path} has no variable {name}"));
    let mut variable = T::default();
    variable.bson_decode(value).unwrap();
    variable
}

/// A file in `tests/fixtures` with MongoDB extended JSON. The order of the keys is kept.
pub fn document(file: &str) -> Document {
    json(file)
}

/// Like [`document`], for a file with a list of documents.
pub fn documents(file: &str) -> Vec<Document> {
    json(file)
}

/// A file in `tests/fixtures` with JSON.
pub fn json<T: DeserializeOwned>(file: &str) -> T {
    let path = format!("tests/fixtures/{file}");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}
