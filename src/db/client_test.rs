use super::*;
use crate::go_test;
use crate::testutil::{block_on, mongo_dbname, serial};

fn new_client() -> Client {
    block_on(Client::new("mongodb", "localhost", 27017, mongo_dbname())).unwrap()
}

#[test]
fn test_new_client() {
    let t = go_test!("TestNewClient");
    let _serial = serial();
    t.run("", || {
        block_on(new_client().close());
    });
}

#[test]
fn test_client_ping_error() {
    let _t = go_test!("TestClient_Ping_error");
    let _serial = serial();
    let client = new_client();
    block_on(client.ping()).unwrap();

    // a disconnected client fails immediately, i.e. not through the context deadline.
    block_on(client.close());
    assert_eq!(block_on(client.ping()), Err(ERR_CLIENT_DISCONNECTED));
}
