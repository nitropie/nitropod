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
    pub fn write_executable_entry(
        &self,
        name: &str,
        release: &str,
        display_name: &str,
        exec: &std::path::Path,
        data_dir: Option<&std::path::Path>,
    ) {
        let mut document = parse(&format!(
            r#"{{
              "schema": "nitropod.generic.executable",
              "version": 1,
              "name": "{name}",
              "release": "{release}",
              "metadata": {{"displayName": "{display_name}"}},
              "exec": "{}"
            }}"#,
            exec.to_string_lossy()
        ))
        .expect("executable document");
        if let Some(dir) = data_dir {
            document.insert("dataDir", Json::String(dir.to_string_lossy().into_owned()));
        }
        self.write_json(
            &format!("catalog/generic/executables/{name}-{release}.json"),
            &document,
        );
    }

    #[allow(dead_code)]
    pub fn write_executable_aliases(&self, entries: &[(&str, &[(&str, &str)])]) {
        let mut aliases_obj = Json::object();
        for (name, pairs) in entries {
            let mut map = Json::object();
            for (alias, release) in *pairs {
                map.insert(*alias, Json::String((*release).to_string()));
            }
            aliases_obj.insert(*name, map);
        }
        let mut document = Json::object();
        document.insert("schema", Json::String("nitropod.aliases".to_string()));
        document.insert("version", Json::Number(1));
        document.insert("executables", aliases_obj);
        self.write_json("catalog/generic/aliases.json", &document);
    }

    #[allow(dead_code)]
    pub fn write_executable_catalog(&self, executables: &[(&str, &std::path::Path)]) {
        for (name, exec) in executables {
            self.write_executable_entry(name, "1.0", name, exec, None);
        }
        let alias_entries: Vec<(&str, &[(&str, &str)])> = executables
            .iter()
            .map(|(name, _)| (*name, [("latest", "1.0")].as_slice()))
            .collect();
        self.write_executable_aliases(&alias_entries);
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
