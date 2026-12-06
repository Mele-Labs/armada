//! Stand-in for Classic's `log`: the same `Note` and `warn` calls, written as one line on stderr. Classic writes
//! the log envelope Fleet reads; this app has no Fleet to read it.

/// A field's value, from what a call hands it.
pub struct Field(String);

impl From<&str> for Field {
    fn from(value: &str) -> Field {
        Field(value.to_string())
    }
}

impl From<String> for Field {
    fn from(value: String) -> Field {
        Field(value)
    }
}

/// One line: how loud, what happened, and its fields.
pub struct Note {
    level: &'static str,
    msg: &'static str,
    fields: Vec<(String, Field)>,
}

impl Note {
    pub fn info(msg: &'static str) -> Note {
        Note { level: "info", msg, fields: Vec::new() }
    }

    pub fn warn(msg: &'static str) -> Note {
        Note { level: "warn", msg, fields: Vec::new() }
    }

    pub fn field(mut self, key: &str, value: impl Into<Field>) -> Note {
        self.fields.push((key.to_string(), value.into()));
        self
    }

    pub fn emit(&self) {
        let fields: String = self.fields.iter().map(|(key, Field(value))| format!(" {key}={value:?}")).collect();
        eprintln!("{} {}{fields}", self.level, self.msg);
    }
}

/// A warning with its fields, in one call.
pub fn warn<const N: usize>(msg: &'static str, fields: [(&str, Field); N]) {
    fields.into_iter().fold(Note::warn(msg), |note, (key, value)| note.field(key, value)).emit();
}
