use std::future::Future;
use std::time::Duration;

use mongodb::bson::{Bson, Document, RawArray, RawBsonRef, RawDocumentBuf, doc};
use mongodb::options::{IndexOptions, WriteConcern};
use mongodb::{Cursor, IndexModel};

use super::command::{Failure, WriteErrors, driver_error, run_write};
use super::deadline::with_timeout;
use super::{
    BulkWriteResult, Client, ERR_EMPTY_IN_REMOVE, ERR_EMPTY_SLICE, ERR_NO_DOCUMENTS, M,
    TIMEOUT_MILLI_TS, UpdatePair, UpdateResult,
};
use crate::gocompat::bson::{
    ARRAY, EMBEDDED_DOCUMENT, from_raw_document, to_document, to_raw_document, write_document,
    write_element, write_element_with,
};
use crate::gocompat::error::{Error, Result};
use crate::gocompat::{GoValue, Map, Slice};

// Limits of the server for one write command.
const MAX_STATEMENTS: usize = 100_000;
const MAX_DOCUMENT_SIZE: usize = 16 * 1024 * 1024;

/// One Mongo collection. Clones are cheap.
///
/// Every operation ends within `TIMEOUT_MILLI_TS`. Filters and updates are structs of `go_struct!`,
/// or maps of [`bson_m!`](crate::bson_m).
///
/// Writes wait for the majority of the replica set. The option is set on each of them, because the
/// driver would also send that of the client with an aggregation.
#[derive(Clone)]
pub struct Collection {
    client: Client,
    name: String,
}

/// `mongo.SingleResult` of a document that was found.
#[derive(Debug, Clone, PartialEq)]
pub struct SingleResult(RawDocumentBuf);

impl SingleResult {
    pub fn decode<T: GoValue + Default>(&self) -> Result<T> {
        from_raw_document(&self.0).map_err(Error::from_display)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    One,
    Many,
}

impl Collection {
    pub(super) fn new(client: Client, name: &str) -> Self {
        Collection {
            client,
            name: name.to_string(),
        }
    }

    #[cfg(test)]
    pub(super) fn client(&self) -> &Client {
        &self.client
    }

    #[cfg(test)]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn documents(&self) -> mongodb::Collection<RawDocumentBuf> {
        self.client.database.collection(&self.name)
    }

    /// Mongo update-one with setOnInsert + upsert operation
    ///
    /// Return:
    ///  1. db-error: Err
    ///  2. created: r.upserted_count != 0
    ///  3. not created: r.upserted_count == 0
    pub async fn create_only(
        &self,
        filter: &(dyn GoValue + Sync),
        update: &(dyn GoValue + Sync),
    ) -> Result<UpdateResult> {
        let update = operator("$setOnInsert", to_raw_document(update));
        self.update_documents(Target::One, filter, update, true)
            .await
    }

    /// Mongo update-one with set + no-upsert operation
    ///
    /// Return:
    ///  1. db-error: Err
    ///  2. updated: r.modified_count != 0
    ///  3. not updated: r.modified_count == 0
    pub async fn update_one_only(
        &self,
        filter: &(dyn GoValue + Sync),
        update: &(dyn GoValue + Sync),
    ) -> Result<UpdateResult> {
        let update = operator("$set", to_raw_document(update));
        self.update_documents(Target::One, filter, update, false)
            .await
    }

    /// Mongo update-one with no-upsert operation.
    ///
    /// WARNING!!! Must ensure that the update part is with $set, $unset.
    ///
    /// Return
    ///  1. db-error: Err
    ///  2. updated: r.modified_count != 0
    ///  3. not updated: r.modified_count == 0
    pub async fn update_one_only_no_set(
        &self,
        filter: &(dyn GoValue + Sync),
        update: &(dyn GoValue + Sync),
    ) -> Result<UpdateResult> {
        let update = to_raw_document(update);
        self.update_documents(Target::One, filter, update, false)
            .await
    }

    /// Mongo update-one with set + no-upsert operation
    ///
    /// Return:
    ///  1. db-err (not found): Err
    ///  2. ret: ret.decode() to get the data. Default to old data. Specify is_new as true if we
    ///     want new data.
    pub async fn find_one_and_update(
        &self,
        filter: &(dyn GoValue + Sync),
        update: &(dyn GoValue + Sync),
        is_new: bool,
    ) -> Result<SingleResult> {
        let update = operator("$set", to_raw_document(update));
        self.find_and_modify(filter, update, is_new).await
    }

    /// Mongo update-one with no-upsert operation.
    ///
    /// \[WARNING\] Must ensure that the update part is with $set, $unset.
    ///
    /// Return:
    ///  1. db-err (not found): Err
    ///  2. ret: ret.decode() to get the data. Default to old data. Specify is_new as true if we
    ///     want new data.
    pub async fn find_one_and_update_no_set(
        &self,
        filter: &(dyn GoValue + Sync),
        update: &(dyn GoValue + Sync),
        is_new: bool,
    ) -> Result<SingleResult> {
        let update = to_raw_document(update);
        self.find_and_modify(filter, update, is_new).await
    }

    /// Mongo update-many with set + no-upsert operation
    pub async fn update_many_only(
        &self,
        filter: &(dyn GoValue + Sync),
        update: &(dyn GoValue + Sync),
    ) -> Result<UpdateResult> {
        let update = operator("$set", to_raw_document(update));
        self.update_many_and_wait(filter, update).await
    }

    /// Mongo update-many with no-upsert operation. Requiring $set/$unset in update.
    ///
    /// Return:
    ///  1. db-error: Err
    ///  2. updated: modified_count != 0
    ///  3. no update: modified_count == 0
    ///  4. no match: matched_count == 0
    pub async fn update_many_only_no_set(
        &self,
        filter: &(dyn GoValue + Sync),
        update: &(dyn GoValue + Sync),
    ) -> Result<UpdateResult> {
        let update = to_raw_document(update);
        self.update_many_and_wait(filter, update).await
    }

    async fn update_many_and_wait(
        &self,
        filter: &(dyn GoValue + Sync),
        update: Result<RawDocumentBuf>,
    ) -> Result<UpdateResult> {
        let result = self
            .update_documents(Target::Many, filter, update, false)
            .await?;
        tokio::time::sleep(Duration::from_millis(1)).await;
        Ok(result)
    }

    /// Mongo update-many with set + upsert operation
    ///
    /// Return:
    ///  1. db-error: Err
    ///  2. updated: modified_count != 0
    ///  3. no update: modified_count == 0
    ///  4. no match: matched_count == 0
    pub async fn update(
        &self,
        filter: &(dyn GoValue + Sync),
        update: &(dyn GoValue + Sync),
    ) -> Result<UpdateResult> {
        let update = operator("$set", to_raw_document(update));
        self.update_documents(Target::Many, filter, update, true)
            .await
    }

    /// Mongo update with setOnInsert + upsert operation
    ///
    /// Return:
    ///  1. db-error: Err
    ///  2. created: upserted_count > 0
    pub async fn bulk_create_only(&self, the_list: &[UpdatePair]) -> Result<BulkWriteResult> {
        self.bulk_update_documents(the_list, Some("$setOnInsert"), true)
            .await
    }

    /// Mongo update with set + no-upsert operation
    ///
    /// Return:
    ///  1. db-error: Err
    ///  2. updated: modified_count > 0
    pub async fn bulk_update_one_only(&self, the_list: &[UpdatePair]) -> Result<BulkWriteResult> {
        self.bulk_update_documents(the_list, Some("$set"), false)
            .await
    }

    /// Mongo update without set and no-upsert operation
    ///
    /// \[WARNING\] Must ensure that the update part is with $set, $unset, $setOnInsert.
    ///
    /// Return:
    ///  1. db-error: Err
    ///  2. updated: modified_count > 0
    pub async fn bulk_update_one_only_no_set(
        &self,
        the_list: &[UpdatePair],
    ) -> Result<BulkWriteResult> {
        self.bulk_update_documents(the_list, None, false).await
    }

    /// Mongo update with set + upsert operation
    ///
    /// Return:
    ///  1. db-error: Err
    ///  2. updated: modified_count > 0 created: upserted_count > 0
    pub async fn bulk_update(&self, the_list: &[UpdatePair]) -> Result<BulkWriteResult> {
        self.bulk_update_documents(the_list, Some("$set"), true)
            .await
    }

    /// Finds the data based on filter. It is no error when nothing is found; the result is nil then.
    ///
    /// Params:
    ///  - limit: no limit if it is not positive.
    ///  - project: `get_fields` of the type of the result.
    ///  - sort: the order matters.
    pub async fn find<T: GoValue + Default>(
        &self,
        filter: &(dyn GoValue + Sync),
        limit: i64,
        project: Option<&Map<String, bool>>,
        sort: Option<Document>,
    ) -> Result<Slice<T>> {
        let filter = to_document(filter)?;
        let project = project.map(|fields| to_document(fields)).transpose()?;
        self.with_timeout(async {
            let documents = self.documents();
            let mut find = documents.find(filter);
            if limit > 0 {
                find = find.limit(limit);
            }
            if let Some(project) = project {
                find = find.projection(project);
            }
            if let Some(sort) = sort {
                find = find.sort(sort);
            }
            let mut cursor = find.await.map_err(driver_error)?;
            let mut found = Slice::default();
            while cursor.advance().await.map_err(driver_error)? {
                found.push(from_raw_document(cursor.current()).map_err(Error::from_display)?);
            }
            Ok(found)
        })
        .await
    }

    /// Return:
    ///  1. db-error: Err
    ///  2. count, at most n if n is positive.
    pub async fn count(&self, filter: &(dyn GoValue + Sync), n: i64) -> Result<i64> {
        let filter = to_document(filter)?;
        self.with_timeout(async {
            let documents = self.documents();
            let mut count = documents.count_documents(filter);
            if let Ok(n @ 1..) = u64::try_from(n) {
                count = count.limit(n);
            }
            Ok(count.await.map_err(driver_error)? as i64)
        })
        .await
    }

    /// Err: `ERR_NO_DOCUMENTS` if not found.
    pub async fn find_one<T: GoValue + Default>(
        &self,
        filter: &(dyn GoValue + Sync),
        project: Option<&Map<String, bool>>,
    ) -> Result<T> {
        let filter = to_document(filter)?;
        let project = project.map(|fields| to_document(fields)).transpose()?;
        self.with_timeout(async {
            let documents = self.documents();
            let mut find = documents.find_one(filter);
            if let Some(project) = project {
                find = find.projection(project);
            }
            let found = find.await.map_err(driver_error)?.ok_or(ERR_NO_DOCUMENTS)?;
            from_raw_document(&found).map_err(Error::from_display)
        })
        .await
    }

    /// Params:
    ///  - filter: Must not be empty.
    pub async fn remove(&self, filter: &M) -> Result<()> {
        if filter.is_empty() {
            return Err(ERR_EMPTY_IN_REMOVE);
        }
        self.delete(to_document(filter)?).await
    }

    async fn delete(&self, filter: Document) -> Result<()> {
        self.with_timeout(async {
            self.documents()
                .delete_many(filter)
                .write_concern(WriteConcern::majority())
                .await
                .map_err(driver_error)?;
            Ok(())
        })
        .await
    }

    /// Removes every document, only in the database of the test run. The indexes stay.
    #[cfg(test)]
    pub async fn drop(&self) -> Result<()> {
        assert_eq!(
            self.client.database.name(),
            crate::testutil::mongo_dbname(),
            "refusing to empty a collection outside of the test database"
        );
        self.delete(doc! {}).await
    }

    /// create index. The name is derived from the keys, as `bid_1_aid_1`.
    pub async fn create_index(&self, keys: Document, options: Option<IndexOptions>) -> Result<()> {
        let index = IndexModel::builder().keys(keys).options(options).build();
        self.with_timeout(async {
            self.documents()
                .create_index(index)
                .write_concern(WriteConcern::majority())
                .await
                .map_err(driver_error)?;
            Ok(())
        })
        .await
    }

    /// create unique index.
    pub async fn create_unique_index(&self, keys: Document) -> Result<()> {
        let options = IndexOptions::builder().unique(true).build();
        self.create_index(keys, Some(options)).await
    }

    /// aggregate with filter (match) and group. The server ends it after `TIMEOUT_MILLI_TS`.
    pub async fn aggregate(
        &self,
        filter: &(dyn GoValue + Sync),
        group: &(dyn GoValue + Sync),
    ) -> Result<Slice<Document>> {
        let pipeline = [
            doc! { "$match": to_document(filter)? },
            doc! { "$group": to_document(group)? },
        ];
        let max_time = Duration::from_millis(TIMEOUT_MILLI_TS.get().0.max(0) as u64);
        let mut cursor: Cursor<Document> = self
            .documents()
            .aggregate(pipeline)
            .max_time(max_time)
            .await
            .map_err(driver_error)?;
        let mut found = Slice::default();
        while cursor.advance().await.map_err(driver_error)? {
            found.push(cursor.deserialize_current().map_err(driver_error)?);
        }
        Ok(found)
    }

    async fn with_timeout<T>(&self, operation: impl Future<Output = Result<T>>) -> Result<T> {
        with_timeout(TIMEOUT_MILLI_TS.get(), operation).await
    }

    async fn update_documents(
        &self,
        target: Target,
        filter: &(dyn GoValue + Sync),
        update: Result<RawDocumentBuf>,
        is_upsert: bool,
    ) -> Result<UpdateResult> {
        let statement = statement(&to_raw_document(filter)?, &update?, target, is_upsert)?;
        self.with_timeout(async {
            let reply = self
                .run_update(&[statement], target, true)
                .await
                .map_err(Failure::into_error)?;
            let upserted_id = reply.upserted.into_iter().next().map(|(_, id)| id);
            Ok(UpdateResult {
                matched_count: reply.n - i64::from(upserted_id.is_some()),
                modified_count: reply.modified,
                upserted_count: i64::from(upserted_id.is_some()),
                upserted_id,
            })
        })
        .await
    }

    async fn bulk_update_documents(
        &self,
        the_list: &[UpdatePair],
        update_operator: Option<&str>,
        is_upsert: bool,
    ) -> Result<BulkWriteResult> {
        if the_list.is_empty() {
            return Err(ERR_EMPTY_SLICE);
        }
        let mut statements = Vec::with_capacity(the_list.len());
        for each in the_list {
            let update = match update_operator {
                Some(name) => operator(name, each.update.clone())?,
                None => each.update.clone()?,
            };
            let filter = each.filter.as_ref().map_err(Clone::clone)?;
            statements.push(statement(filter, &update, Target::One, is_upsert)?);
        }
        self.with_timeout(self.run_bulk(&statements)).await
    }

    async fn run_bulk(&self, statements: &[RawDocumentBuf]) -> Result<BulkWriteResult> {
        let mut result = BulkWriteResult::default();
        let mut errors = WriteErrors::default();
        let mut offset = 0;
        while offset < statements.len() {
            let batch = &statements[offset..];
            let batch = &batch[..batch_length(batch)];
            // Not ordered, so the statements after a failed one are still run.
            match self.run_update(batch, Target::One, false).await {
                Ok(reply) => {
                    result.matched_count += reply.n - reply.upserted.len() as i64;
                    result.modified_count += reply.modified;
                    result.upserted_count += reply.upserted.len() as i64;
                    let upserted = reply.upserted.into_iter();
                    result
                        .upserted_ids
                        .extend(upserted.map(|(index, id)| (index + offset as i64, id)));
                }
                Err(Failure::Write(failed)) => {
                    errors.messages.extend(failed.messages);
                    errors.write_concern_error =
                        failed.write_concern_error.or(errors.write_concern_error);
                }
                Err(failure) => return Err(failure.into_error()),
            }
            offset += batch.len();
        }
        if errors.is_empty() {
            Ok(result)
        } else {
            Err(errors.to_error("bulk write exception"))
        }
    }

    async fn run_update(
        &self,
        statements: &[RawDocumentBuf],
        target: Target,
        is_ordered: bool,
    ) -> std::result::Result<UpdateReply, Failure> {
        let reply = run_write(&self.client, target == Target::One, |out| {
            write_element(out, b"update", &self.name)?;
            write_element(out, b"ordered", &is_ordered)?;
            write_element_with(out, b"updates", |out| {
                write_document(out, |out| {
                    for (i, statement) in statements.iter().enumerate() {
                        write_raw(out, i.to_string().as_bytes(), statement)?;
                    }
                    Ok(())
                })?;
                Ok(ARRAY)
            })
        })
        .await?;
        Ok(UpdateReply::read(&reply))
    }

    async fn find_and_modify(
        &self,
        filter: &(dyn GoValue + Sync),
        update: Result<RawDocumentBuf>,
        is_new: bool,
    ) -> Result<SingleResult> {
        let filter = to_raw_document(filter)?;
        let update = update?;
        check_update(&update)?;
        self.with_timeout(async {
            let reply = run_write(&self.client, true, |out| {
                write_element(out, b"findAndModify", &self.name)?;
                if is_new {
                    write_element(out, b"new", &true)?;
                }
                write_raw(out, b"query", &filter)?;
                write_raw(out, b"update", &update)?;
                write_element(out, b"upsert", &false)
            })
            .await
            .map_err(Failure::into_error)?;
            match reply.get_document("value") {
                Ok(found) => Ok(SingleResult(found.to_owned())),
                Err(_) => Err(ERR_NO_DOCUMENTS),
            }
        })
        .await
    }
}

/// What the server answers to one `update` command.
struct UpdateReply {
    /// Including the upserted documents.
    n: i64,
    modified: i64,
    upserted: Vec<(i64, Bson)>,
}

impl UpdateReply {
    fn read(reply: &RawDocumentBuf) -> Self {
        let upserted = reply.get_array("upserted").ok();
        UpdateReply {
            n: number(reply.get("n").ok().flatten()),
            modified: number(reply.get("nModified").ok().flatten()),
            upserted: upserted.map(Self::read_upserted).unwrap_or_default(),
        }
    }

    fn read_upserted(upserted: &RawArray) -> Vec<(i64, Bson)> {
        upserted
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let entry = entry.as_document()?;
                let id = entry.get("_id").ok()??;
                // The write is done, so an id that is not valid UTF-8 must not make it an error.
                let id = Bson::try_from(id).unwrap_or(Bson::Null);
                Some((number(entry.get("index").ok()?), id))
            })
            .collect()
    }
}

fn number(value: Option<RawBsonRef<'_>>) -> i64 {
    match value {
        Some(RawBsonRef::Int32(n)) => i64::from(n),
        Some(RawBsonRef::Int64(n)) => n,
        Some(RawBsonRef::Double(n)) => n as i64,
        _ => 0,
    }
}

/// `bson.M{name: update}`
fn operator(name: &str, update: Result<RawDocumentBuf>) -> Result<RawDocumentBuf> {
    let update = update?;
    let mut out = Vec::new();
    write_document(&mut out, |out| write_raw(out, name.as_bytes(), &update))?;
    RawDocumentBuf::from_bytes(out).map_err(Error::from_display)
}

/// `createUpdateDoc`
fn statement(
    filter: &RawDocumentBuf,
    update: &RawDocumentBuf,
    target: Target,
    is_upsert: bool,
) -> Result<RawDocumentBuf> {
    check_update(update)?;
    let mut out = Vec::new();
    write_document(&mut out, |out| {
        write_raw(out, b"q", filter)?;
        write_raw(out, b"u", update)?;
        if target == Target::Many {
            write_element(out, b"multi", &true)?;
        }
        write_element(out, b"upsert", &is_upsert)
    })?;
    RawDocumentBuf::from_bytes(out).map_err(Error::from_display)
}

/// `ensureDollarKey`. Without it, a document without an operator would replace the stored one.
fn check_update(update: &RawDocumentBuf) -> Result<()> {
    let first = update.iter().next();
    let Some((key, _)) = first.transpose().map_err(Error::from_display)? else {
        return Err(Error::new("update document must have at least one element"));
    };
    if !key.as_str().starts_with('$') {
        return Err(Error::new(
            "update document must contain key beginning with '$'",
        ));
    }
    Ok(())
}

fn write_raw(out: &mut Vec<u8>, key: &[u8], document: &RawDocumentBuf) -> Result<()> {
    write_element_with(out, key, |out| {
        out.extend_from_slice(document.as_bytes());
        Ok(EMBEDDED_DOCUMENT)
    })
}

/// How many statements fit into one command, at least one.
fn batch_length(statements: &[RawDocumentBuf]) -> usize {
    // The type and the key of an array element, "99999" being the longest one.
    const ELEMENT_OVERHEAD: usize = 7;
    let mut size = 0;
    let fitting = statements.iter().take(MAX_STATEMENTS).take_while(|each| {
        size += each.as_bytes().len() + ELEMENT_OVERHEAD;
        size <= MAX_DOCUMENT_SIZE
    });
    fitting.count().max(1)
}
