use crate::gocompat::Error;

pub const ERR_INVALID_OP: Error = Error::new("invalid op");
pub const ERR_EMPTY_IN_REMOVE: Error = Error::new("nil in remove");

pub const ERR_RDB_ALREADY_EXISTS: Error = Error::new("rdb already exists");

/// `mongo.ErrNoDocuments`
pub const ERR_NO_DOCUMENTS: Error = Error::new("mongo: no documents in result");
/// `mongo.ErrEmptySlice`
pub const ERR_EMPTY_SLICE: Error = Error::new("must provide at least one element in input slice");
/// `mongo.ErrClientDisconnected`
pub const ERR_CLIENT_DISCONNECTED: Error = Error::new("client is disconnected");
/// `redis.Nil`
pub const ERR_REDIS_NIL: Error = Error::new("redis: nil");
/// `context.DeadlineExceeded`
pub const ERR_DEADLINE_EXCEEDED: Error = Error::new("context deadline exceeded");
