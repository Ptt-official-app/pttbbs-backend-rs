use crate::go_newtype;
use crate::gocompat::Bytes;

go_newtype! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct BoardStatAttr(pub u8) with BoardStatAttr::string;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct BrdAttr(pub u32);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct BSortBy(pub isize);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ChessCode(pub u8);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct CommentType(pub u8) with CommentType::string;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct FileMode(pub u8);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct PagerMode(pub u8);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct PERM(pub u32);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct PERM2(pub u32);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct RestrictReason(pub u8) with RestrictReason::string;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct SubjectType(pub isize);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct UFlag(pub u32);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct UserOpMode(pub u8);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct WithMe_t(pub u32);
}

/// Flag sets: `|`, and the Go method that tests for any of the given bits.
macro_rules! flags {
    ($($name:ident $has:ident;)*) => {$(
        impl std::ops::BitOr for $name {
            type Output = Self;

            fn bitor(self, other: Self) -> Self {
                $name(self.0 | other.0)
            }
        }

        impl std::ops::BitOrAssign for $name {
            fn bitor_assign(&mut self, other: Self) {
                self.0 |= other.0;
            }
        }

        impl std::ops::BitAnd for $name {
            type Output = Self;

            fn bitand(self, other: Self) -> Self {
                $name(self.0 & other.0)
            }
        }

        impl std::ops::Not for $name {
            type Output = Self;

            fn not(self) -> Self {
                $name(!self.0)
            }
        }

        impl $name {
            pub fn $has(self, other: Self) -> bool {
                self.0 & other.0 != 0
            }
        }
    )*};
}

flags! {
    BoardStatAttr has_attr;
    BrdAttr has_perm;
    FileMode has_mode;
    PERM has_user_perm;
    PERM2 has_perm2;
    UFlag has_user_flag;
}

macro_rules! values {
    ($ty:ident: $($name:ident = $value:expr;)*) => {
        $(pub const $name: $ty = $ty($value);)*
    };
}

values! { BoardStatAttr:
    NBRD_INVALID = 0;
    NBRD_FAV = 1;
    NBRD_BOARD = 2;
    NBRD_LINE = 4;
    NBRD_FOLDER = 8;
    NBRD_TAG = 16;
    NBRD_UNREAD = 32;
    NBRD_SYMBOLIC = 64;
}

impl BoardStatAttr {
    pub fn string(&self) -> String {
        match *self {
            NBRD_INVALID => "invalid",
            NBRD_FAV => "fav",
            NBRD_BOARD => "board",
            NBRD_LINE => "line",
            NBRD_FOLDER => "folder",
            NBRD_TAG => "tag",
            NBRD_UNREAD => "unread",
            NBRD_SYMBOLIC => "symbolic",
            _ => "unknown",
        }
        .to_string()
    }
}

values! { BrdAttr:
    BRD_NOCOUNT = 0x0000_0002;
    BRD_GROUPBOARD = 0x0000_0008;
    BRD_HIDE = 0x0000_0010;
    BRD_POSTMASK = 0x0000_0020;
    BRD_ANONYMOUS = 0x0000_0040;
    BRD_DEFAULTANONYMOUS = 0x0000_0080;
    BRD_NOCREDIT = 0x0000_0100;
    BRD_VOTEBOARD = 0x0000_0200;
    BRD_WARNEL = 0x0000_0400;
    BRD_TOP = 0x0000_0800;
    BRD_NORECOMMEND = 0x0000_1000;
    BRD_ANGELANONYMOUS = 0x0000_2000;
    BRD_BMCOUNT = 0x0000_4000;
    BRD_SYMBOLIC = 0x0000_8000;
    BRD_NOBOO = 0x0001_0000;
    BRD_RESTRICTEDPOST = 0x0004_0000;
    BRD_GUESTPOST = 0x0008_0000;
    BRD_COOLDOWN = 0x0010_0000;
    BRD_CPLOG = 0x0020_0000;
    BRD_NOFASTRECMD = 0x0040_0000;
    BRD_IPLOGRECMD = 0x0080_0000;
    BRD_OVER18 = 0x0100_0000;
    BRD_NOREPLY = 0x0200_0000;
    BRD_ALIGNEDCMT = 0x0400_0000;
    BRD_NOSELFDELPOST = 0x0800_0000;
    BRD_BM_MASK_CONTENT = 0x1000_0000;
}

values! { BSortBy:
    BSORT_BY_NAME = 0;
    BSORT_BY_CLASS = 1;
}

values! { CommentType:
    COMMENT_TYPE_UNKNOWN = 0;
    COMMENT_TYPE_RECOMMEND = 1;
    COMMENT_TYPE_BOO = 2;
    COMMENT_TYPE_COMMENT = 3;
    COMMENT_TYPE_FORWARD = 4;
    COMMENT_TYPE_REPLY = 5;
    COMMENT_TYPE_EDIT = 6;
    COMMENT_TYPE_DELETED = 7;
    COMMENT_TYPE_BASIC = 3;
    COMMENT_TYPE_BASIC_DATE = 4;
}

impl CommentType {
    pub fn string(&self) -> String {
        match *self {
            COMMENT_TYPE_RECOMMEND => "recommend",
            COMMENT_TYPE_BOO => "boo",
            COMMENT_TYPE_COMMENT => "comment",
            COMMENT_TYPE_REPLY => "reply",
            COMMENT_TYPE_EDIT => "edit",
            COMMENT_TYPE_FORWARD => "forward",
            COMMENT_TYPE_DELETED => "deleted",
            _ => "unknown",
        }
        .to_string()
    }

    /// The colored Big5 symbol of the comment.
    pub fn bytes(self) -> Bytes {
        match self {
            COMMENT_TYPE_RECOMMEND => b"\x1b[1;37m\xb1\xc0".into(),
            COMMENT_TYPE_BOO => b"\x1b[1;31m\xbcN".into(),
            COMMENT_TYPE_COMMENT => b"\x1b[1;31m\xa1\xf7".into(),
            _ => Bytes::nil(),
        }
    }
}

values! { FileMode:
    FILE_NONE = 0x00;
    FILE_LOCAL = 0x01;
    FILE_READ = 0x01;
    FILE_MARKED = 0x02;
    FILE_DIGEST = 0x04;
    FILE_REPLIED = 0x04;
    FILE_BOTTOM = 0x08;
    FILE_MULTI = 0x08;
    FILE_SOLVED = 0x10;
    FILE_HIDE = 0x20;
    FILE_BID = 0x20;
    FILE_BM = 0x40;
    FILE_VOTE = 0x40;
    FILE_ANONYMOUS = 0x80;
}

values! { PagerMode:
    PAGER_OFF = 0;
    PAGER_ON = 1;
    PAGER_DISABLE = 2;
    PAGER_ANTIWB = 3;
    PAGER_FRIENDONLY = 4;
}

values! { PERM:
    PERM_INVALID = 0;
    PERM_BASIC = 0o1;
    PERM_CHAT = 0o2;
    PERM_PAGE = 0o4;
    PERM_POST = 0o10;
    PERM_LOGINOK = 0o20;
    PERM_MAILLIMIT = 0o40;
    PERM_CLOAK = 0o100;
    PERM_SEECLOAK = 0o200;
    PERM_XEMPT = 0o400;
    PERM_SYSOPHIDE = 0o1000;
    PERM_BM = 0o2000;
    PERM_ACCOUNTS = 0o4000;
    PERM_CHATROOM = 0o10000;
    PERM_BOARD = 0o20000;
    PERM_SYSOP = 0o40000;
    PERM_BBSADM = 0o100000;
    PERM_NOTOP = 0o200000;
    PERM_VIOLATELAW = 0o400000;
    PERM_ANGEL = 0o1000000;
    PERM_NOREGCODE = 0o2000000;
    PERM_VIEWSYSOP = 0o4000000;
    PERM_LOGUSER = 0o10000000;
    PERM_NOCITIZEN = 0o20000000;
    PERM_SYSSUPERSUBOP = 0o40000000;
    PERM_ACCTREG = 0o100000000;
    PERM_PRG = 0o200000000;
    PERM_ACTION = 0o400000000;
    PERM_PAINT = 0o1000000000;
    PERM_POLICE_MAN = 0o2000000000;
    PERM_SYSSUBOP = 0o4000000000;
    PERM_OLDSYSOP = 0o10000000000;
    PERM_POLICE = 0o20000000000;
}

impl PERM {
    pub fn has_basic_user_perm(self, perm: Self) -> bool {
        self.has_user_perm(PERM_BASIC) && self.has_user_perm(perm)
    }
}

values! { PERM2:
    PERM2_INVALID = 0;
    PERM2_ID_EMAIL = 1;
}

values! { RestrictReason:
    RESTRICT_REASON_NONE = 0;
    RESTRICT_REASON_FORBIDDEN = 1;
    RESTRICT_REASON_HIDDEN = 2;
    RESTRICT_REASON_NUMLOGIN_DAYS = 3;
    RESTRICT_REASON_BADPOST = 4;
}

impl RestrictReason {
    pub fn string(&self) -> String {
        match *self {
            RESTRICT_REASON_NONE => "none",
            RESTRICT_REASON_FORBIDDEN => "forbidden",
            RESTRICT_REASON_HIDDEN => "hidden",
            RESTRICT_REASON_NUMLOGIN_DAYS => "logindays",
            RESTRICT_REASON_BADPOST => "badpost",
            _ => "invalid",
        }
        .to_string()
    }
}

values! { SubjectType:
    SUBJECT_NORMAL = 0;
    SUBJECT_REPLY = 1;
    SUBJECT_FORWARD = 2;
    SUBJECT_LOCKED = 3;
    SUBJECT_DELETED = 4;
}

values! { UFlag:
    UF_FAV_NOHILIGHT = 0x0000_0001;
    UF_FAV_ADDNEW = 0x0000_0002;
    UF_FRIEND = 0x0000_0010;
    UF_BRDSORT = 0x0000_0020;
    UF_ADBANNER = 0x0000_0040;
    UF_ADBANNER_USONG = 0x0000_0080;
    UF_DBCS_AWARE = 0x0000_0200;
    UF_DBCS_NOINTRESC = 0x0000_0400;
    UF_DBCS_DROP_REPEAT = 0x0000_0800;
    UF_NO_MODMARK = 0x0000_1000;
    UF_COLORED_MODMARK = 0x0000_2000;
    UF_DEFBACKUP = 0x0001_0000;
    UF_NEW_ANGEL_PAGER = 0x0002_0000;
    UF_REJ_OUTTAMAIL = 0x0004_0000;
    UF_SECURE_LOGIN = 0x0008_0000;
    UF_FOREIGN = 0x0010_0000;
    UF_LIVERIGHT = 0x0020_0000;
    UF_MENU_LIGHTBAR = 0x0100_0000;
    UF_CURSOR_ASCII = 0x0200_0000;
}

values! { UserOpMode:
    USER_OP_LOGIN = 42;
}
