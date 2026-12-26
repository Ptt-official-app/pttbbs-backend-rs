use crate::gocompat::Slice;
use crate::types::Time8861;
use crate::{go_newtype, go_string_type, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CommunityView {
        pub tags: Slice<CommunityTagsView> => Tags json:"tags";
        pub can_modify: bool => CanModify json:"can_mod";
        pub community_actions: CommunityActions => CommunityActions json:"community_actions,omitempty";
        pub community: Community => Community json:"community";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CommunityTagsView {
        pub color: String => Color json:"color";
        pub deleted: bool => Deleted json:"deleted";
        pub updated_at: Time8861 => UpdatedAt json:"updated_at,omitempty";
        pub published_at: Time8861 => PublishedAt json:"published_at";
        pub community_id: isize => CommunityID json:"community_id";
        pub summary: String => Summary json:"summary,omitempty";
        pub display_name: String => DisplayName json:"display_name,omitempty";
        pub name: String => Name json:"name";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CommunityActions {
        pub notifications: CommunityNotificationsMode => Notifications json:"notifications,omitempty";
        pub follow_state: CommunityFollowerState => FollowState json:"follow_state,omitempty";
        pub ban_expires_at: Time8861 => BanExpiresAt json:"ban_expires_at,omitempty";
        pub received_ban_at: Time8861 => ReceivedBanAt json:"received_ban_at,omitempty";
        pub become_moderator_at: Time8861 => BecomeModeratorAt json:"became_moderator_at,omitempty";
        pub blocked_at: Time8861 => BlockedAt json:"blocked_at,omitempty";
        pub followed_at: Time8861 => FollowedAt json:"followed_at,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Community {
        pub comment_downvotes: VoteSettings => CommentDownvotes json:"comment_downvotes";
        pub comment_upvotes: VoteSettings => CommentUpvotes json:"comment_upvotes";
        pub post_downvotes: VoteSettings => PostDownvotes json:"post_downvotes";
        pub post_upvotes: VoteSettings => PostUpvotes json:"post_upvotes";
        pub local_removed: bool => LocalRemoved json:"local_removed";
        pub unresolved_report_count: isize => UnresolvedReportCount json:"unresolved_report_count";
        pub report_count: isize => ReportCount json:"report_count";
        pub subscribers_local: isize => SubscribersLocal json:"subscribers_local";
        pub users_active_half_year: isize => UsersActiveHalfYear json:"users_active_half_year";
        pub users_active_month: isize => UsersActiveMonth json:"users_active_month";
        pub users_active_week: isize => UsersActiveWeek json:"users_active_week";
        pub users_active_day: isize => UsersActiveDay json:"users_active_day";
        pub comments: isize => Comments json:"comments";
        pub posts: isize => Posts json:"posts";
        pub subscribers: isize => Subscribers json:"subscribers";
        pub summary: String => Summary json:"summary,omitempty";
        pub visibility: CommunityVisibility => Visibility json:"visibility";
        pub instance_id: isize => InstanceID json:"instance_id";
        pub posting_restricted_to_mods: bool => PostingRestrictedToMods json:"posting_restricted_to_mods";
        pub banner: DbURL => Banner json:"banner,omitempty";
        pub icon: DbURL => Icon json:"icon,omitempty";
        pub last_refreshed_at: Time8861 => LastRefreshedAt json:"last_refreshed_at";
        pub local: bool => Local json:"local";
        pub ap_id: DbURL => APID json:"ap_id";
        pub nsfw: bool => NSFW json:"nsfw";
        pub deleted: bool => Deleted json:"deleted";
        pub updated_at: Time8861 => UpdatedAt json:"updated_at,omitempty";
        pub published_at: Time8861 => PublishedAt json:"published_at";
        pub removed: bool => Removed json:"removed";
        pub sidebar: String => Sidebar json:"sidebar,omitempty";
        pub title: String => Title json:"title,omitempty";
        pub name: String => Name json:"name";
        pub id: CommunityId => ID json:"id";
    }
}

go_newtype! {
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct CommunityNotificationsMode(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct CommunityFollowerState(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct VoteSettings(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct CommunityVisibility(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct DbURL(pub String);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct CommunityId(pub isize);
}

go_string_type!(
    CommunityNotificationsMode,
    CommunityFollowerState,
    VoteSettings,
    CommunityVisibility,
    DbURL
);
