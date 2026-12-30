//! Shared JSON fixture mutation helpers.

use nitropod::json::{parse, Json};

use std::collections::BTreeMap;
use std::fs;

use crate::support::{fixture_root, TempRoot};

#[allow(dead_code)]
pub fn fixture_json(relative: &str) -> Json {
    let text = fs::read_to_string(fixture_root().join(relative))
        .unwrap_or_else(|error| panic!("read fixture {}: {}", relative, error));
    parse(&text).unwrap_or_else(|error| panic!("parse fixture {}: {}", relative, error))
}

#[allow(dead_code)]
pub fn object_mut(value: &mut Json) -> &mut BTreeMap<String, Json> {
    value.as_object_mut().expect("object")
}

#[allow(dead_code)]
pub fn field_mut<'a>(value: &'a mut Json, key: &str) -> &'a mut Json {
    object_mut(value)
        .get_mut(key)
        .unwrap_or_else(|| panic!("missing field {}", key))
}

#[allow(dead_code)]
pub fn array_mut(value: &mut Json) -> &mut Vec<Json> {
    match value {
        Json::Array(items) => items,
        _ => panic!("expected array"),
    }
}

impl TempRoot {
    pub fn read_json(&self, relative: &str) -> Json {
        let text = fs::read_to_string(self.path().join(relative))
            .unwrap_or_else(|error| panic!("read {}: {}", relative, error));
        parse(&text).unwrap_or_else(|error| panic!("parse {}: {}", relative, error))
    }

    #[allow(dead_code)]
    pub fn write_executable_catalog(&self, executables: &[(&str, &std::path::Path)]) {
        let mut latest = String::new();
        for (index, (name, exec)) in executables.iter().enumerate() {
            let document = parse(&format!(
                r#"{{
                  "schema": "nitropod.generic.executable",
                  "version": 1,
                  "name": "{name}",
                  "release": "1.0",
                  "metadata": {{"displayName": "{name}"}},
                  "exec": "{}"
                }}"#,
                exec.to_string_lossy()
            ))
            .expect("executable document");
            self.write_json(
                &format!("catalog/generic/executables/{name}-1.0.json"),
                &document,
            );
            if index > 0 {
                latest.push(',');
            }
            latest.push_str(&format!(r#""{name}": {{"latest": "1.0"}}"#));
        }
        let aliases = parse(&format!(
            r#"{{"schema": "nitropod.aliases", "version": 1, "executables": {{{latest}}}}}"#
        ))
        .expect("aliases document");
        self.write_json("catalog/generic/aliases.json", &aliases);
    }

    pub fn write_json(&self, relative: &str, value: &Json) {
        let path = self.path().join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create fixture directory");
        }
        fs::write(&path, format!("{}\n", value.to_pretty_string()))
            .unwrap_or_else(|error| panic!("write {}: {}", relative, error));
    }

    pub fn mutate(&self, relative: &str, edit: impl FnOnce(&mut Json)) {
        let mut value = self.read_json(relative);
        edit(&mut value);
        self.write_json(relative, &value);
    }
}
