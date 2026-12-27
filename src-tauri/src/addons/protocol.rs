//! Messages between MOTH and an addon's process, one JSON object per line.
//!
//! The addon's side is not trusted: whatever comes from it is limited in size and
//! checked before use.

use std::{
    collections::HashSet,
    io::{self, BufRead, Read, Write},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

const MAX_LINE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_BLOCKS: usize = 1000;
const MAX_ITEMS: usize = 5000;

/// The addon answers each of these with `Done`, except `Reply`.
#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToAddon {
    Start {
        code: String,
        moth_version: String,
        api_version: String,
        tabs: Vec<String>,
        commands: Vec<String>,
        settings: Map<String, Value>,
    },
    Settings {
        values: Map<String, Value>,
    },
    Command {
        id: String,
    },
    OpenTab {
        id: String,
    },
    CloseTab {
        id: String,
    },
    Action {
        tab: String,
        action: String,
        value: Value,
    },
    Timer {
        id: u32,
    },
    /// A sound played to its end.
    AudioEnded {
        track: u64,
    },
    /// The answer to `Call`.
    Reply {
        #[serde(default)]
        value: Value,
        error: Option<String>,
    },
}

impl ToAddon {
    /// Whether the user has just asked for something. Only then may an addon
    /// change what MOTH shows.
    pub fn is_from_user(&self) -> bool {
        matches!(self, Self::Command { .. } | Self::Action { .. })
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromAddon {
    /// Asks MOTH for something, and waits for `Reply`.
    Call {
        request: Value,
    },
    Log {
        text: String,
    },
    Done {
        views: Vec<View>,
        error: Option<String>,
    },
    /// The addon cannot go on.
    Failed {
        reason: String,
    },
}

/// What a tab shows now.
#[derive(Debug, Deserialize, Serialize)]
pub struct View {
    pub tab: String,
    #[serde(default)]
    pub blocks: Value,
    pub error: Option<String>,
}

/// One piece of a tab. It is only data, so MOTH decides how it looks and works.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Block {
    Heading {
        text: String,
    },
    Text {
        text: String,
        #[serde(default)]
        tone: Tone,
    },
    Button {
        label: String,
        action: String,
        /// Whether to move focus to it when it appears.
        #[serde(default)]
        focus: bool,
    },
    Input {
        label: String,
        value: String,
        action: String,
        #[serde(default)]
        focus: bool,
    },
    /// Like `Input`, but its action follows every change.
    Search {
        label: String,
        value: String,
        action: String,
        /// The action for the Enter key.
        enter: String,
    },
    Slider {
        label: String,
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        #[serde(default)]
        detail: String,
        action: String,
        /// The action for each change while the user is still dragging.
        #[serde(default)]
        live: Option<String>,
    },
    Checkbox {
        label: String,
        checked: bool,
        action: String,
    },
    Choice {
        label: String,
        value: String,
        options: Vec<BlockOption>,
        action: String,
    },
    List {
        label: String,
        items: Vec<Item>,
        action: String,
        /// What can be done with any of the items.
        #[serde(default)]
        menu: Vec<MenuEntry>,
    },
    /// Side by side, filling the tab. Blocks after it stay at the bottom.
    Columns {
        side: Vec<Block>,
        main: Vec<Block>,
    },
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    #[default]
    Normal,
    Muted,
    Danger,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BlockOption {
    value: String,
    label: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    id: String,
    title: String,
    #[serde(default)]
    detail: String,
    /// Whether it stands out as the one that is open or playing.
    #[serde(default)]
    current: bool,
}

/// Its action gets the item's id and this value.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MenuEntry {
    label: String,
    action: String,
    #[serde(default)]
    value: Value,
}

pub fn parse_blocks(value: Value) -> Result<Vec<Block>, String> {
    let blocks: Vec<Block> = serde_json::from_value(value)
        .map_err(|e| format!("this tab's content is not valid: {e}"))?;
    let mut size = Size::default();
    let mut columns = 0;
    for block in &blocks {
        if let Block::Columns { side, main } = block {
            columns += 1;
            for block in side.iter().chain(main) {
                size.add(block)?;
            }
        } else {
            size.add(block)?;
        }
    }
    if columns > 1 {
        return Err("a tab can have columns once".into());
    }
    if size.blocks > MAX_BLOCKS || size.items > MAX_ITEMS {
        return Err(format!(
            "this tab shows too much: the limit is {MAX_BLOCKS} blocks and {MAX_ITEMS} list items"
        ));
    }
    Ok(blocks)
}

#[derive(Default)]
struct Size {
    blocks: usize,
    items: usize,
}

impl Size {
    /// Counts a block, and checks what its type alone cannot rule out.
    fn add(&mut self, block: &Block) -> Result<(), String> {
        self.blocks += 1;
        match block {
            Block::Choice { options, .. } => {
                self.items += options.len();
                if has_repeats(options.iter().map(|option| &option.value)) {
                    return Err("two options have the same value".into());
                }
            }
            Block::List { items, menu, .. } => {
                self.items += items.len() + menu.len();
                if has_repeats(items.iter().map(|item| &item.id)) {
                    return Err("two items in a list have the same id".into());
                }
            }
            Block::Slider { min, max, step, .. } if min >= max || *step <= 0.0 => {
                return Err("a slider needs a min below its max, and a step above 0".into());
            }
            Block::Columns { .. } => return Err("columns cannot hold columns".into()),
            _ => {}
        }
        Ok(())
    }
}

fn has_repeats<'a>(mut texts: impl Iterator<Item = &'a String>) -> bool {
    let mut seen = HashSet::new();
    !texts.all(|text| seen.insert(text))
}

pub fn send(output: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    output.write_all(&line)?;
    output.flush()
}

/// Returns `None` when the other side has gone.
pub fn receive<T: DeserializeOwned>(input: &mut impl BufRead) -> io::Result<Option<T>> {
    let mut line = Vec::new();
    input
        .by_ref()
        .take(MAX_LINE_BYTES)
        .read_until(b'\n', &mut line)?;
    if line.is_empty() {
        return Ok(None);
    }
    if line.last() != Some(&b'\n') {
        return Err(io::Error::other("a message was too large or cut short"));
    }
    Ok(Some(serde_json::from_slice(&line)?))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn blocks_are_checked() {
        let good = json!([{"type": "text", "text": "hi"}, {"type": "button", "label": "Go", "action": "go"}]);
        assert_eq!(parse_blocks(good).unwrap().len(), 2);
        let item = json!({"id": "a", "title": "A"});
        for bad in [
            json!([{"type": "html", "html": "<script>"}]),
            json!([{"type": "text", "text": "hi", "style": "position: fixed"}]),
            json!([{"type": "list", "label": "L", "action": "a", "items": [item, item]}]),
            json!(vec![json!({"type": "text", "text": ""}); MAX_BLOCKS + 1]),
            json!([{"type": "columns", "side": [], "main": [{"type": "columns", "side": [], "main": []}]}]),
            json!([{"type": "columns", "side": [], "main": []}, {"type": "columns", "side": [], "main": []}]),
            json!([{"type": "columns", "side": [], "main": vec![json!({"type": "text", "text": ""}); MAX_BLOCKS + 1]}]),
            json!([{"type": "slider", "label": "S", "value": 1, "min": 5, "max": 5, "step": 1, "action": "a"}]),
            json!("text"),
        ] {
            assert!(parse_blocks(bad).is_err());
        }
    }

    #[test]
    fn endless_lines_are_refused() {
        let mut endless = io::BufReader::new(io::repeat(b'x'));
        assert!(receive::<Value>(&mut endless).is_err());
    }
}
