//! `geniza new`: record a thought. With `--from-prompt <key>`, an input whose body is a logged prompt's text, word
//! for word by construction (decision 43327688): the key is what the prompt hook printed into the agent's context.

use crate::capture;
use crate::commands::args::WriterArgs;
use crate::commands::common::{Make, body_text, cause_ids, current_session, make, s_list};
use crate::ledger::{self, Event};
use crate::output::outln;
use crate::paths::Paths;
use crate::store::{Realm, Store};
use crate::validate::NEW_THOUGHT_KINDS;
use crate::write::apply;
use anyhow::{Result, bail};
use clap::Args;
use clap::builder::PossibleValuesParser;

#[derive(Args, Debug)]
pub(crate) struct NewArgs {
    /// Title of the thought
    #[arg(long)]
    pub(crate) title: String,
    /// The kind (default: note; input with --from-prompt)
    #[arg(long, value_parser = PossibleValuesParser::new(NEW_THOUGHT_KINDS))]
    pub(crate) kind: Option<String>,
    /// Record a logged prompt as an input: its key (`p-…`, printed by the prompt hook) supplies the body
    #[arg(long, value_name = "KEY", conflicts_with = "body")]
    pub(crate) from_prompt: Option<String>,
    /// Older thought this one replaces (repeatable)
    #[arg(long)]
    pub(crate) supersedes: Vec<String>,
    #[command(flatten)]
    pub(crate) w: WriterArgs,
}

pub(crate) fn run(p: &Paths, a: &NewArgs) -> Result<()> {
    let mut store = Store::load(p);
    let sup = cause_ids(&store, &a.supersedes, None, Some(Realm::Thought))?;
    let kind = a.kind.as_deref().unwrap_or(if a.from_prompt.is_some() { "input" } else { "note" });
    let text = match &a.from_prompt {
        Some(key) => Some(prompt_text(p, key, kind)?),
        None => body_text(a.w.body.as_deref())?,
    };
    let parents = cause_ids(&store, &a.w.parent, None, None)?;
    let mut m = Make::thought(&a.title, kind, text, parents);
    if !sup.is_empty() {
        m.extra = vec![("supersedes", s_list(sup))];
    }
    let t = make(p, &a.w.who, &a.w.tag, m)?;
    let id = t.id().to_string();
    apply(&mut store, vec![t])?;
    if let Some(key) = &a.from_prompt {
        let mut e = Event::now("input", &current_session().unwrap_or_default(), true);
        e.key = key.clone();
        e.item = id.clone();
        ledger::append(p, &e)?;
    }
    outln!("{id}");
    Ok(())
}

/// The text of the logged prompt `key`, for an input.
fn prompt_text(p: &Paths, key: &str, kind: &str) -> Result<String> {
    if kind != "input" {
        bail!("--from-prompt records an input; leave out --kind or pass --kind input");
    }
    if !capture::is_key(key) {
        bail!("'{key}' is not a prompt key (p- and six hex digits, as the prompt hook prints it)");
    }
    let events = ledger::read(p);
    let Some(e) = capture::find_prompt(&events, key, current_session().as_deref()) else {
        bail!("no prompt {key} in this clone's session ledger (prompts are logged only while recording is on)");
    };
    if e.text.trim().is_empty() {
        bail!("prompt {key} was logged without its text; record it with --body instead");
    }
    Ok(e.text.clone())
}
