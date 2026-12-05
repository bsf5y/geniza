//! The domain model: typed identifiers, timestamps, authors, kinds, statuses, relations, and the memory item
//! itself. A kind-specific field on the wrong kind cannot be represented here, so parsing a file into an `Item`
//! is where most of validation happens.

use jiff::fmt::temporal::Pieces;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use std::fmt;
use std::path::PathBuf;

/// Characters of an ID shown as its short form (the last ones: the random part of a UUIDv7).
pub(crate) const SHORT: usize = 8;

/// Read a value from front matter as a string, through its own parser.
macro_rules! read_as_text {
    ($t:ty, $parse:expr) => {
        impl<'de> serde::Deserialize<'de> for $t {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let s = <String as serde::Deserialize>::deserialize(d)?;
                $parse(&s).map_err(serde::de::Error::custom)
            }
        }
    };
}

// ------------------------------------------------------------------ identifiers

/// A memory item's ID: a UUIDv7, so IDs sort in creation order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Id(uuid::Uuid);

impl Id {
    /// A new ID. The `uuid` crate's shared v7 context keeps them strictly increasing within this process, so
    /// items made in the same millisecond still sort in creation order.
    pub(crate) fn new() -> Id {
        Id(uuid::Uuid::now_v7())
    }

    /// Parse a canonical ID: a lowercase, hyphenated UUIDv7.
    pub(crate) fn parse(s: &str) -> Result<Id, String> {
        let bad = || format!("'{s}' is not a lowercase UUIDv7");
        let u = uuid::Uuid::try_parse(s).map_err(|_| bad())?;
        let canonical = u.hyphenated().to_string() == s;
        let variant = matches!(u.as_bytes()[8] >> 6, 0b10);
        if !canonical || u.get_version_num() != 7 || !variant {
            return Err(bad());
        }
        Ok(Id(u))
    }

    /// The 32 hex digits, without hyphens.
    pub(crate) fn hex(&self) -> String {
        self.0.simple().to_string()
    }

    /// The short form shown to people and used in file names: the last eight hex digits.
    pub(crate) fn short(&self) -> String {
        let h = self.hex();
        h[h.len() - SHORT..].to_string()
    }

    /// The creation time the ID carries, in milliseconds since the Unix epoch.
    pub(crate) fn millis(&self) -> i64 {
        self.0.as_bytes()[..6].iter().fold(0i64, |acc, b| (acc << 8) | i64::from(*b))
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.hyphenated())
    }
}

read_as_text!(Id, Id::parse);

// ------------------------------------------------------------------ timestamps

/// A stored timestamp: an instant with the UTC offset it was recorded in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp(ZonedDateTime);

impl Stamp {
    /// Now, in the system time zone, to the second.
    pub(crate) fn now() -> Stamp {
        let now = ZonedDateTime::now();
        let secs = Timestamp::from_second(now.timestamp().as_second()).unwrap_or_else(|_| now.timestamp());
        Stamp(secs.to_zoned_datetime(TimeZone::fixed(now.offset())))
    }

    /// Parse an RFC 3339 timestamp with an offset (`2026-12-04T10:52:45-06:00`, or `Z`).
    pub(crate) fn parse(text: &str) -> Result<Stamp, String> {
        let bad = || format!("'{text}' is not an ISO 8601 timestamp with offset");
        let shaped = text.len() >= 20 && text.as_bytes()[10] == b'T';
        let ts: Timestamp = text.parse().map_err(|_| bad())?;
        let offset = Pieces::parse(text).ok().and_then(|p| p.to_numeric_offset()).ok_or_else(bad)?;
        if !shaped {
            return Err(bad());
        }
        Ok(Stamp(ts.to_zoned_datetime(TimeZone::fixed(offset))))
    }

    pub(crate) fn instant(&self) -> Timestamp {
        self.0.timestamp()
    }

    /// The wall-clock time as recorded (in the stored offset).
    pub(crate) fn zoned(&self) -> &ZonedDateTime {
        &self.0
    }

    /// How a timestamp is shown in listings: a local date and time.
    pub(crate) fn when(&self) -> String {
        self.instant().to_zoned_datetime(TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string()
    }
}

impl fmt::Display for Stamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let frac = if self.0.subsec_nanosecond() == 0 { "" } else { "%.f" };
        write!(f, "{}", self.0.strftime(&format!("%Y-%m-%dT%H:%M:%S{frac}%:z")))
    }
}

/// In front matter a timestamp is a TOML offset date-time, not a string.
impl<'de> serde::Deserialize<'de> for Stamp {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let at = <toml::value::Datetime as serde::Deserialize>::deserialize(d)?;
        Stamp::parse(&at.to_string()).map_err(serde::de::Error::custom)
    }
}

// ------------------------------------------------------------------ string enums

/// A value written as one of a fixed set of words.
pub(crate) trait Word: Copy + 'static {
    const WORDS: &'static [Self];
    fn word(&self) -> &'static str;

    fn parse(s: &str) -> Option<Self> {
        Self::WORDS.iter().copied().find(|x| x.word() == s)
    }

    /// The words of the given values, comma-separated, for messages.
    fn list(of: &[Self]) -> String {
        of.iter().map(|x| x.word()).collect::<Vec<_>>().join(", ")
    }
}

/// An enum whose variants are stored and typed as fixed words; also usable as a clap value.
macro_rules! word_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $word:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub(crate) enum $name { $($variant),+ }

        impl $name {
            pub(crate) const ALL: &'static [$name] = &[$($name::$variant),+];

            pub(crate) fn name(&self) -> &'static str {
                match self { $($name::$variant => $word),+ }
            }
        }

        impl Word for $name {
            const WORDS: &'static [$name] = Self::ALL;
            fn word(&self) -> &'static str {
                self.name()
            }
        }

        read_as_text!($name, |s: &str| {
            <$name as Word>::parse(s)
                .ok_or_else(|| format!("'{s}' is not one of {}", <$name as Word>::list(<$name>::ALL)))
        });

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.pad(self.name())
            }
        }

        impl clap::ValueEnum for $name {
            fn value_variants<'a>() -> &'a [Self] {
                Self::ALL
            }
            fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
                Some(clap::builder::PossibleValue::new(self.name()))
            }
        }
    };
}

word_enum!(
    /// What a thought is.
    ThoughtKind {
        Input => "input",
        Note => "note",
        Question => "question",
        Resolution => "resolution",
        Link => "link",
        Status => "status",
        Topology => "topology",
        Summary => "summary",
        Revision => "revision",
    }
);

word_enum!(
    /// What an engram is.
    EngramKind {
        Concept => "concept",
        Decision => "decision",
        Outcome => "outcome",
        Implementation => "implementation",
        Artifact => "artifact",
        Note => "note",
    }
);

word_enum!(
    /// The status an engram stores. `Superseded` is derived for every engram written since supersession became
    /// a link; it is read here only because one early engram stores it.
    EngramStatus {
        Exploring => "exploring",
        Proposed => "proposed",
        Decided => "decided",
        Accepted => "accepted",
        Implemented => "implemented",
        Abandoned => "abandoned",
        Superseded => "superseded",
    }
);

impl EngramStatus {
    /// The statuses that can be set: `superseded` is derived, never set.
    pub(crate) const SETTABLE: &'static [EngramStatus] = &[
        EngramStatus::Exploring,
        EngramStatus::Proposed,
        EngramStatus::Decided,
        EngramStatus::Accepted,
        EngramStatus::Implemented,
        EngramStatus::Abandoned,
    ];

    pub(crate) fn settable(&self) -> bool {
        Self::SETTABLE.contains(self)
    }
}

word_enum!(
    /// An item's effective status: stored, or derived from newer records. Listed in display order.
    Status {
        Recorded => "recorded",
        Resolved => "resolved",
        Exploring => "exploring",
        Proposed => "proposed",
        Decided => "decided",
        Accepted => "accepted",
        Implemented => "implemented",
        Superseded => "superseded",
        Abandoned => "abandoned",
    }
);

impl From<EngramStatus> for Status {
    fn from(s: EngramStatus) -> Status {
        match s {
            EngramStatus::Exploring => Status::Exploring,
            EngramStatus::Proposed => Status::Proposed,
            EngramStatus::Decided => Status::Decided,
            EngramStatus::Accepted => Status::Accepted,
            EngramStatus::Implemented => Status::Implemented,
            EngramStatus::Abandoned => Status::Abandoned,
            EngramStatus::Superseded => Status::Superseded,
        }
    }
}

impl Status {
    /// No longer current: superseded or abandoned.
    pub(crate) fn retired(&self) -> bool {
        matches!(self, Status::Superseded | Status::Abandoned)
    }
}

word_enum!(
    /// A typed relation between two engrams.
    Relation {
        PartOf => "part-of",
        Refines => "refines",
        DependsOn => "depends-on",
        ExampleOf => "example-of",
        Supersedes => "supersedes",
        Contradicts => "contradicts",
        RelatesTo => "relates-to",
    }
);

impl Relation {
    /// The name shown on the target of the relation.
    pub(crate) fn inverse(&self) -> &'static str {
        match self {
            Relation::PartOf => "has-part",
            Relation::Refines => "refined-by",
            Relation::DependsOn => "required-by",
            Relation::ExampleOf => "has-example",
            Relation::Supersedes => "superseded-by",
            Relation::Contradicts => "contradicts",
            Relation::RelatesTo => "relates-to",
        }
    }

    /// Whether the relation must not form a cycle.
    pub(crate) fn acyclic(&self) -> bool {
        !matches!(self, Relation::Contradicts | Relation::RelatesTo)
    }

    /// Parse a relation name, with the allowed names in the error.
    pub(crate) fn need(s: &str) -> Result<Relation, String> {
        Relation::parse(s).ok_or_else(|| format!("unknown relation '{s}' (allowed: {})", Relation::list(Relation::ALL)))
    }
}

word_enum!(
    /// Thoughts are sequential memory, engrams episodic memory.
    Realm {
        Thought => "thought",
        Engram => "engram",
    }
);

/// The kind of any item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Thought(ThoughtKind),
    Engram(EngramKind),
}

impl Kind {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Kind::Thought(k) => k.name(),
            Kind::Engram(k) => k.name(),
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.name())
    }
}

impl PartialEq<ThoughtKind> for Kind {
    fn eq(&self, other: &ThoughtKind) -> bool {
        *self == Kind::Thought(*other)
    }
}

impl PartialEq<EngramKind> for Kind {
    fn eq(&self, other: &EngramKind) -> bool {
        *self == Kind::Engram(*other)
    }
}

// ------------------------------------------------------------------ authors

word_enum!(
    /// Who can author an item.
    AuthorKind {
        Human => "human",
        Ai => "ai",
    }
);

/// `human:<name>` or `ai:<name>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Author {
    pub(crate) kind: AuthorKind,
    pub(crate) name: String,
}

impl Author {
    pub(crate) fn parse(s: &str) -> Result<Author, String> {
        let bad = || format!("'{s}' does not look like human:<name> or ai:<name>");
        let (kind, name) = s.split_once(':').ok_or_else(bad)?;
        let kind = AuthorKind::parse(kind).ok_or_else(bad)?;
        if name.is_empty() || name.chars().any(char::is_whitespace) {
            return Err(bad());
        }
        Ok(Author { kind, name: name.to_string() })
    }

    pub(crate) fn is_ai(&self) -> bool {
        self.kind == AuthorKind::Ai
    }
}

impl fmt::Display for Author {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.kind, self.name)
    }
}

read_as_text!(Author, Author::parse);

// ------------------------------------------------------------------ references

/// A relation from one engram to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Link {
    #[serde(deserialize_with = "relation")]
    pub(crate) rel: Relation,
    pub(crate) to: Id,
}

/// A relation, with the allowed names in the error.
fn relation<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Relation, D::Error> {
    let s = <String as serde::Deserialize>::deserialize(d)?;
    Relation::need(&s).map_err(serde::de::Error::custom)
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.rel, self.to)
    }
}

/// A question: a bullet under `## Open questions` in an item's body (by the hash of its text), or the item
/// itself when it is a question thought.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct QuestionRef {
    pub(crate) item: Id,
    pub(crate) question: Option<String>,
}

impl fmt::Display for QuestionRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.question {
            Some(h) => write!(f, "{}#{h}", self.item),
            None => write!(f, "{}", self.item),
        }
    }
}

/// An artifact file an engram carries: its path under the memory root and its sha256.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FileRef {
    pub(crate) path: String,
    pub(crate) sha256: String,
}

impl fmt::Display for FileRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.path, self.sha256)
    }
}

// ------------------------------------------------------------------ items

/// What a thought records, with the fields only that kind carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Act {
    Input,
    Note,
    Question,
    /// Answers questions, optionally pointing at the engram that holds the answer.
    Resolution {
        resolves: Vec<QuestionRef>,
        answer: Option<Id>,
    },
    /// Asserts or retracts relations of the subject engram.
    Link {
        subject: Id,
        asserts: Vec<Link>,
        retracts: Vec<Link>,
    },
    /// Sets the status of the subject engram.
    Status {
        subject: Id,
        sets: EngramStatus,
    },
    /// A change to the topic tree: engrams relocated, or a topic created, renamed or moved.
    Topology {
        relocates: Vec<Id>,
        from: Option<String>,
        to: Option<String>,
    },
    /// A materialized view over other items.
    Summary {
        summarizes: Vec<Id>,
        view: String,
        materialized: Option<Stamp>,
        digest: String,
    },
    /// Legacy: a record that items were edited, from before memory became immutable.
    Revision {
        revises: Vec<Id>,
    },
}

impl Act {
    pub(crate) fn kind(&self) -> ThoughtKind {
        match self {
            Act::Input => ThoughtKind::Input,
            Act::Note => ThoughtKind::Note,
            Act::Question => ThoughtKind::Question,
            Act::Resolution { .. } => ThoughtKind::Resolution,
            Act::Link { .. } => ThoughtKind::Link,
            Act::Status { .. } => ThoughtKind::Status,
            Act::Topology { .. } => ThoughtKind::Topology,
            Act::Summary { .. } => ThoughtKind::Summary,
            Act::Revision { .. } => ThoughtKind::Revision,
        }
    }

    /// The act of a kind, with its fields empty. None for the kinds that need a subject.
    pub(crate) fn plain(kind: ThoughtKind) -> Option<Act> {
        Some(match kind {
            ThoughtKind::Input => Act::Input,
            ThoughtKind::Note => Act::Note,
            ThoughtKind::Question => Act::Question,
            ThoughtKind::Resolution => Act::Resolution { resolves: vec![], answer: None },
            ThoughtKind::Topology => Act::Topology { relocates: vec![], from: None, to: None },
            ThoughtKind::Summary => {
                Act::Summary { summarizes: vec![], view: String::new(), materialized: None, digest: String::new() }
            }
            ThoughtKind::Revision => Act::Revision { revises: vec![] },
            ThoughtKind::Link | ThoughtKind::Status => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Thought {
    pub(crate) parents: Vec<Id>,
    pub(crate) supersedes: Vec<Id>,
    pub(crate) act: Act,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Engram {
    pub(crate) kind: EngramKind,
    pub(crate) status: EngramStatus,
    pub(crate) formed_from: Vec<Id>,
    pub(crate) links: Vec<Link>,
    pub(crate) files: Vec<FileRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Data {
    Thought(Thought),
    Engram(Engram),
}

/// A memory item: a thought or an engram, with its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) path: PathBuf,
    pub(crate) body: String,
    pub(crate) id: Id,
    pub(crate) aliases: Vec<String>,
    pub(crate) title: String,
    pub(crate) author: Author,
    /// The thinker that recorded it: `claude-code:<session>[/<spawn>…]`.
    pub(crate) agent: Option<String>,
    pub(crate) recorded_by: Option<Author>,
    pub(crate) created: Stamp,
    /// Legacy: when the file was last edited, from before memory became immutable.
    pub(crate) updated: Option<Stamp>,
    pub(crate) tags: Vec<String>,
    pub(crate) data: Data,
}

const NO_IDS: &[Id] = &[];

impl Item {
    pub(crate) fn id(&self) -> Id {
        self.id
    }

    pub(crate) fn short(&self) -> String {
        self.id.short()
    }

    pub(crate) fn title(&self) -> String {
        self.title.clone()
    }

    pub(crate) fn realm(&self) -> Realm {
        match self.data {
            Data::Thought(_) => Realm::Thought,
            Data::Engram(_) => Realm::Engram,
        }
    }

    pub(crate) fn kind(&self) -> Kind {
        match &self.data {
            Data::Thought(t) => Kind::Thought(t.act.kind()),
            Data::Engram(e) => Kind::Engram(e.kind),
        }
    }

    pub(crate) fn thought(&self) -> Option<&Thought> {
        match &self.data {
            Data::Thought(t) => Some(t),
            Data::Engram(_) => None,
        }
    }

    pub(crate) fn thought_mut(&mut self) -> Option<&mut Thought> {
        match &mut self.data {
            Data::Thought(t) => Some(t),
            Data::Engram(_) => None,
        }
    }

    pub(crate) fn engram(&self) -> Option<&Engram> {
        match &self.data {
            Data::Engram(e) => Some(e),
            Data::Thought(_) => None,
        }
    }

    pub(crate) fn engram_mut(&mut self) -> Option<&mut Engram> {
        match &mut self.data {
            Data::Engram(e) => Some(e),
            Data::Thought(_) => None,
        }
    }

    pub(crate) fn act(&self) -> Option<&Act> {
        self.thought().map(|t| &t.act)
    }

    pub(crate) fn is_thought(&self) -> bool {
        self.thought().is_some()
    }

    pub(crate) fn is_engram(&self) -> bool {
        self.engram().is_some()
    }

    pub(crate) fn is_revision(&self) -> bool {
        matches!(self.act(), Some(Act::Revision { .. }))
    }

    /// Provenance parents: a thought's parents, an engram's formed_from.
    pub(crate) fn sources(&self) -> &[Id] {
        match &self.data {
            Data::Thought(t) => &t.parents,
            Data::Engram(e) => &e.formed_from,
        }
    }

    /// A thought's parents (none for an engram).
    pub(crate) fn parents(&self) -> &[Id] {
        self.thought().map_or(NO_IDS, |t| &t.parents)
    }

    /// An engram's source thoughts (none for a thought).
    pub(crate) fn formed_from(&self) -> &[Id] {
        self.engram().map_or(NO_IDS, |e| &e.formed_from)
    }

    /// The older thoughts a thought replaces (an engram supersedes through a link).
    pub(crate) fn supersedes(&self) -> &[Id] {
        self.thought().map_or(NO_IDS, |t| &t.supersedes)
    }

    pub(crate) fn revises(&self) -> &[Id] {
        match self.act() {
            Some(Act::Revision { revises }) => revises,
            _ => NO_IDS,
        }
    }

    pub(crate) fn relocates(&self) -> &[Id] {
        match self.act() {
            Some(Act::Topology { relocates, .. }) => relocates,
            _ => NO_IDS,
        }
    }

    pub(crate) fn summarizes(&self) -> &[Id] {
        match self.act() {
            Some(Act::Summary { summarizes, .. }) => summarizes,
            _ => NO_IDS,
        }
    }

    pub(crate) fn resolves(&self) -> &[QuestionRef] {
        match self.act() {
            Some(Act::Resolution { resolves, .. }) => resolves,
            _ => &[],
        }
    }

    /// The engram that holds a resolution's answer.
    pub(crate) fn answer(&self) -> Option<Id> {
        match self.act() {
            Some(Act::Resolution { answer, .. }) => *answer,
            _ => None,
        }
    }

    /// The engram a link or status thought acts on.
    pub(crate) fn subject(&self) -> Option<Id> {
        match self.act() {
            Some(Act::Link { subject, .. } | Act::Status { subject, .. }) => Some(*subject),
            _ => None,
        }
    }

    /// A summary's view definition ("" for anything else).
    pub(crate) fn view(&self) -> &str {
        match self.act() {
            Some(Act::Summary { view, .. }) => view,
            _ => "",
        }
    }

    /// An engram's artifact files.
    pub(crate) fn files(&self) -> &[FileRef] {
        self.engram().map_or(&[], |e| &e.files)
    }
}

#[cfg(test)]
pub(crate) mod testing {
    //! Builders for unit tests.
    use super::*;

    /// A UUIDv7 whose last hex digits are `tail`, for readable test IDs.
    pub(crate) fn id(tail: &str) -> Id {
        let base = "01a00000-0000-7000-8000-000000000000";
        Id::parse(&format!("{}{tail}", &base[..base.len() - tail.len()])).unwrap()
    }

    fn item(id: Id, title: &str, data: Data) -> Item {
        Item {
            path: PathBuf::from(format!("/m/{id}.md")),
            body: String::new(),
            id,
            aliases: vec![],
            title: title.to_string(),
            author: Author::parse("ai:test").unwrap(),
            agent: None,
            recorded_by: None,
            created: Stamp::parse("2026-12-04T10:52:45-06:00").unwrap(),
            updated: None,
            tags: vec![],
            data,
        }
    }

    pub(crate) fn thought(id: Id, title: &str, act: Act) -> Item {
        item(id, title, Data::Thought(Thought { parents: vec![], supersedes: vec![], act }))
    }

    pub(crate) fn engram(id: Id, title: &str, status: EngramStatus, links: Vec<Link>) -> Item {
        let e = Engram { kind: EngramKind::Decision, status, formed_from: vec![], links, files: vec![] };
        item(id, title, Data::Engram(e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_well_formed_and_strictly_increasing() {
        // O3: the generator is well-formed and strictly increasing within a process.
        let ids: Vec<Id> = (0..2000).map(|_| Id::new()).collect();
        for x in &ids {
            assert_eq!(Id::parse(&x.to_string()), Ok(*x));
        }
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted, ids);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        assert!((ids[0].millis() - now).abs() < 60_000);
    }

    #[test]
    fn ids_must_be_canonical_uuid7() {
        let good = "01a24179-7cfe-76d5-9e48-d8bd4e4c5e86";
        let id = Id::parse(good).unwrap();
        assert_eq!(id.to_string(), good);
        assert_eq!(id.short(), "4e4c5e86");
        assert_eq!(id.hex(), good.replace('-', ""));
        for bad in [
            "",
            "NOT-A-UUID",
            "01A24179-7CFE-76D5-9E48-D8BD4E4C5E86",
            "01a241797cfe76d59e48d8bd4e4c5e86",
            "01a24179-7cfe-46d5-9e48-d8bd4e4c5e86",
            "01a24179-7cfe-76d5-1e48-d8bd4e4c5e86",
        ] {
            assert!(Id::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ids_sort_like_their_text() {
        let mut ids = [testing::id("b2"), testing::id("a"), testing::id("c1")];
        let mut texts: Vec<String> = ids.iter().map(Id::to_string).collect();
        ids.sort();
        texts.sort();
        assert_eq!(ids.iter().map(Id::to_string).collect::<Vec<_>>(), texts);
    }

    #[test]
    fn stamps_keep_their_offset_and_text() {
        for text in ["2026-12-04T10:52:45-06:00", "2026-12-04T10:52:45+05:30", "2026-12-04T10:52:45.5+00:00"] {
            assert_eq!(Stamp::parse(text).unwrap().to_string(), text);
        }
        assert_eq!(Stamp::parse("2026-12-04T10:52:45Z").unwrap().to_string(), "2026-12-04T10:52:45+00:00");
        let z = Stamp::parse("2026-12-04T10:52:45-06:00").unwrap();
        assert_eq!((z.zoned().hour(), z.zoned().offset().seconds()), (10, -21600));
        for bad in ["", "yesterday", "2026-12-04", "2026-12-04T10:52", "2026-13-01T00:00:00Z", "2026-02-30T00:00:00Z"] {
            assert!(Stamp::parse(bad).is_err(), "{bad}");
        }
        let now = Stamp::now();
        assert_eq!(now.to_string().len(), 25, "{now}");
        assert_eq!(Stamp::parse(&now.to_string()).unwrap(), now);
    }

    #[test]
    fn authors_are_human_or_ai() {
        let a = Author::parse("ai:claude").unwrap();
        assert!(a.is_ai());
        assert_eq!(a.to_string(), "ai:claude");
        assert_eq!(Author::parse("human:wes-cravens").unwrap().kind, AuthorKind::Human);
        for bad in ["", "claude", "bot:x", "ai:", "ai:two words"] {
            assert!(Author::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn words_round_trip() {
        for r in Relation::ALL {
            assert_eq!(Relation::parse(r.name()), Some(*r));
        }
        assert_eq!(Relation::parse("bogus"), None);
        assert!(Relation::need("bogus").unwrap_err().contains("allowed: part-of, refines"));
        assert!(!EngramStatus::Superseded.settable());
        assert_eq!(Status::from(EngramStatus::Accepted).name(), "accepted");
        assert_eq!(Kind::Thought(ThoughtKind::Note).name(), Kind::Engram(EngramKind::Note).name());
        assert!(Kind::Thought(ThoughtKind::Summary) == ThoughtKind::Summary);
    }
}
