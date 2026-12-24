//! Finding things in YouTube's answers by their names, at any depth: YouTube moves a card to another place
//! more often than it changes the card.

use serde_json::Value;

/// Calls `found` for every value with one of these names, in the order of the lists. What lies inside a hit
/// is not searched again, and nothing below a name in `not_in` is looked at.
pub(crate) fn each<'a>(
    node: &'a Value,
    names: &[&str],
    not_in: &[&str],
    found: &mut impl FnMut(&'a str, &'a Value),
) {
    match node {
        Value::Object(fields) => {
            for (name, value) in fields {
                if names.contains(&name.as_str()) {
                    found(name, value);
                } else if !not_in.contains(&name.as_str()) {
                    each(value, names, not_in, found);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                each(item, names, not_in, found);
            }
        }
        _ => {}
    }
}

/// The first value with this name, at any depth.
pub(crate) fn first<'a>(node: &'a Value, name: &str) -> Option<&'a Value> {
    match node {
        Value::Object(fields) => fields
            .get(name)
            .or_else(|| fields.values().find_map(|value| first(value, name))),
        Value::Array(items) => items.iter().find_map(|item| first(item, name)),
        _ => None,
    }
}

pub(crate) fn holds(node: &Value, name: &str) -> bool {
    first(node, name).is_some()
}

/// YouTube writes a text in three ways: `content`, `simpleText`, or `runs` that belong together.
pub(crate) fn text(node: &Value) -> Option<String> {
    if let Some(text) = node
        .get("content")
        .or_else(|| node.get("simpleText"))
        .and_then(Value::as_str)
    {
        return Some(text.to_owned());
    }
    let runs = node.get("runs")?.as_array()?;
    let text: String = runs
        .iter()
        .filter_map(|run| run.get("text")?.as_str())
        .collect();
    (!text.is_empty()).then_some(text)
}

/// The one JSON value that stands after `mark` in a page.
pub(crate) fn value_after(page: &str, mark: &str) -> Option<Value> {
    let start = page.find(mark)? + mark.len();
    serde_json::Deserializer::from_str(&page[start..])
        .into_iter::<Value>()
        .next()?
        .ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_text_has_three_shapes() {
        for shape in [
            json!({"content": "A & b"}),
            json!({"simpleText": "A & b"}),
            json!({"runs": [{"text": "A "}, {"text": "& b"}]}),
        ] {
            assert_eq!(text(&shape).unwrap(), "A & b");
        }
        assert_eq!(text(&json!({"other": 1})), None);
    }

    #[test]
    fn a_value_in_a_page_ends_where_json_ends() {
        let page = r#"<script>var ytInitialData = {"a": "};</script>"};</script>"#;
        assert_eq!(
            value_after(page, "var ytInitialData = ").unwrap(),
            json!({"a": "};</script>"})
        );
        assert_eq!(value_after(page, "var other = "), None);
    }
}
