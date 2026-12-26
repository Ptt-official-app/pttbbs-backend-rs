use crate::go_newtype;

go_newtype! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Fnv64_t(pub u64);
}
