//! Generic template documents.

use crate::document::{
    check_document_header, invalid, object_value, parse_choice_set, parse_display_section,
    parse_rules, parse_template_options, string_array, string_field, ChoiceSet, DisplayDecl,
    DocumentError, DocumentKind, PathGrammar, Rule, TemplateOption,
};
use crate::json::Json;

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenericTemplate {
    pub id: String,
    pub system: String,
    pub executable: ChoiceSet,
    pub args: Vec<String>,
    pub options: BTreeMap<String, TemplateOption>,
    pub rules: Vec<Rule>,
    pub display: Option<DisplayDecl>,
}

impl GenericTemplate {
    pub(crate) fn parse_at(
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
    ) -> Result<Self, DocumentError> {
        let kind = DocumentKind::GenericTemplate;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let id = string_field(object, "id", schema_id, location)?.to_string();
        if id.contains('@') {
            return Err(invalid(
                location,
                schema_id,
                format!("template id \"{}\" must not contain @", id),
            ));
        }
        let system = string_field(object, "system", schema_id, location)?.to_string();
        let executable_value = object
            .get("executable")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"executable\""))?;
        let executable = parse_choice_set(executable_value, schema_id, location)?;
        let args_value = object
            .get("args")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"args\""))?;
        let args = string_array(args_value, "args", schema_id, location)?;
        let options_value = object
            .get("options")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"options\""))?;
        let options = parse_template_options(options_value, schema_id, location)?;
        let rules_value = object
            .get("rules")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"rules\""))?;
        let rules = parse_rules(rules_value, schema_id, location, grammar)?;
        let display = parse_display_section(object, schema_id, location)?;
        Ok(GenericTemplate {
            id,
            system,
            executable,
            args,
            options,
            rules,
            display,
        })
    }
}
