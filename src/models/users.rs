/// The iDevGames-side structure describing what a user is. A User may "have"
/// one or more other kinds of persona, such as a Github record if that user
/// logged in using Github.
#[derive(Debug, toasty::Model)]
pub struct User {
    /// A unique id for this user.
    #[key]
    #[auto]
    pub id: i32,

    /// The local name of this user.
    pub name: String,
}
