#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    Ready,
    Password,
    Pair,
    Settings,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: String, // opaque, not a label; stable identifier for focus
    pub title: String,
    pub subtitle: String,
    pub icon: String, // freedesktop symbolic icon name
    pub connected: bool,
    pub saved: bool,
    pub out_of_range: bool,
    pub secured: bool,
    pub access: Access, // what is required to connect (saved usually Ready)
    pub details: Vec<(String, String)>,
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Snapshot {
    pub powered: bool,
    pub items: Vec<Item>,
    pub status: String,
}
pub enum Action {
    Power(bool),
    Scan,
    StopScan,
    Connect(Item, Option<String>),
    Disconnect(Item),
    Forget(Item),
}
pub enum PromptKind {
    Confirm,
    Pin,
    Passkey,
    Display,
}
pub struct Prompt {
    pub kind: PromptKind,
    pub message: String,
    // Some("") confirms, None cancels. For Display only, no operation required.
    pub reply: Box<dyn FnOnce(Option<String>)>,
}
pub type Ask = std::rc::Rc<dyn Fn(Prompt)>;
