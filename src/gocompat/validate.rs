//! The `binding:"required"` check of go-playground/validator, the only rule the backend uses.

use super::{GoStruct, GoValue};

/// gin's `binding.Validator.ValidateStruct`. Values that are not structs are always valid.
pub fn validate(value: &dyn GoValue) -> Result<(), String> {
    let Some(value) = value.as_struct() else {
        return Ok(());
    };
    let mut errors = Vec::new();
    collect_errors(value, value.struct_name(), &mut errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn collect_errors(value: &dyn GoStruct, namespace: &str, errors: &mut Vec<String>) {
    for (i, meta) in value.fields().iter().enumerate() {
        let field = value.field(i);
        let name = meta.go_name;
        let rules = meta.tag("binding");
        if rules == "-" {
            continue;
        }
        // The validator ignores `required` on a struct and checks its fields instead.
        if let Some(nested) = field.as_struct() {
            collect_errors(nested, &format!("{namespace}.{name}"), errors);
        } else if field.is_zero() && rules.split(',').any(|rule| rule == "required") {
            errors.push(format!(
                "Key: '{namespace}.{name}' Error:Field validation for '{name}' failed on the 'required' tag"
            ));
        }
    }
}
