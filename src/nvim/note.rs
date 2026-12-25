//! Ichki Lua modulidan keladigan xabarlar: `rpcnotify(0, "qalam", tur, ma'lumot)`.

use rmpv::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Buffer {
    pub id: i64,
    pub path: String,
    pub modified: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub buffers: Vec<Buffer>,
    pub current: i64,
    pub cwd: String,
    pub branch: String,
    pub filetype: String,
    pub errors: u64,
    pub warnings: u64,
    pub servers: String,
    /// Hech narsa ochilmagan: boshlash sahifasi ko'rinadi.
    pub start: bool,
    /// Oxirgi fayllarning to'liq yo'li, faqat `start` paytida.
    pub recent: Vec<String>,
}

impl State {
    pub fn current_path(&self) -> Option<&str> {
        let buffer = self.buffers.iter().find(|b| b.id == self.current)?;
        Some(buffer.path.as_str()).filter(|p| !p.is_empty())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub text: String,
    pub detail: String,
    pub path: Option<String>,
    pub line: u64,
    pub col: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    State(State),
    Pick {
        title: String,
        items: Vec<Item>,
    },
    Action(String),
    /// Claude panelini och; port 0 bo'lsa editorga ulanmaydi.
    Claude(u16),
    /// Diskdagi fayllar o'zgardi.
    Files,
}

struct Map<'a>(&'a [(Value, Value)]);

impl Map<'_> {
    fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k.as_str() == Some(key)).map(|(_, v)| v)
    }
    fn text(&self, key: &str) -> String {
        self.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
    }
    fn number(&self, key: &str) -> u64 {
        self.get(key).and_then(Value::as_u64).unwrap_or(0)
    }
    fn list(&self, key: &str) -> impl Iterator<Item = Map<'_>> {
        let items = self.get(key).and_then(Value::as_array);
        items.into_iter().flatten().filter_map(|v| v.as_map()).map(|m| Map(m))
    }
}

impl Note {
    pub fn parse(params: &Value) -> Option<Note> {
        let [kind, data] = params.as_array()?.as_slice() else { return None };
        let map = Map(data.as_map().map_or(&[], |m| m.as_slice()));
        Some(match kind.as_str()? {
            "state" => Note::State(State {
                buffers: map
                    .list("buffers")
                    .map(|b| Buffer {
                        id: b.number("id") as i64,
                        path: b.text("path"),
                        modified: b.get("modified").and_then(Value::as_bool).unwrap_or(false),
                    })
                    .collect(),
                current: map.number("current") as i64,
                cwd: map.text("cwd"),
                branch: map.text("branch"),
                filetype: map.text("filetype"),
                errors: map.number("errors"),
                warnings: map.number("warnings"),
                servers: map.text("servers"),
                start: map.get("start").and_then(Value::as_bool).unwrap_or(false),
                recent: map
                    .get("recent")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p.as_str().map(str::to_owned))
                    .collect(),
            }),
            "pick" => Note::Pick {
                title: map.text("title"),
                items: map
                    .list("items")
                    .map(|i| Item {
                        text: i.text("text"),
                        detail: i.text("detail"),
                        path: i.get("path").and_then(Value::as_str).map(str::to_owned),
                        line: i.number("line"),
                        col: i.number("col"),
                    })
                    .collect(),
            },
            "claude" => Note::Claude(map.number("port") as u16),
            "action" => Note::Action(map.text("name")),
            "files" => Note::Files,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(items: Vec<(&str, Value)>) -> Value {
        Value::Map(items.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    #[test]
    fn parses_state_and_ignores_unknown() {
        let buffer =
            map(vec![("id", 3.into()), ("path", "/a/b.py".into()), ("modified", true.into())]);
        let state = map(vec![("buffers", Value::Array(vec![buffer])), ("current", 3.into())]);
        let Some(Note::State(s)) = Note::parse(&Value::Array(vec!["state".into(), state])) else {
            panic!("state kutilgan edi");
        };
        assert_eq!(s.current_path(), Some("/a/b.py"));
        assert!(s.buffers[0].modified);
        assert_eq!(Note::parse(&Value::Array(vec!["yangi".into(), Value::Nil])), None);
        assert_eq!(Note::parse(&Value::Nil), None);
    }
}
