//! `sf.ui.describe` が返す宣言パネル。

use serde_json::{Value, json};

pub(crate) fn describe(id: &str) -> Value {
    json!({
        "panels": [{
            "panel": {
                "schema": 1,
                "root": {
                    "id": format!("{id}.root"),
                    "kind": "column",
                    "children": [
                        {
                            "id": format!("{id}.form"),
                            "kind": "form",
                            "children": [{
                                "id": format!("{id}.name"),
                                "kind": "input",
                                "value": { "source": "state", "key": "name" }
                            }]
                        },
                        {
                            "id": format!("{id}.jobs"),
                            "kind": "list",
                            "items": { "source": "state", "key": "jobs" },
                            "item": {
                                "id": format!("{id}.row"),
                                "kind": "button",
                                "label": { "source": "item", "key": "title" },
                                "action": format!("{id}.ui.run")
                            }
                        },
                        {
                            "id": format!("{id}.run"),
                            "kind": "button",
                            "label": { "source": "literal", "value": { "type": "text", "value": "Run" } },
                            "action": format!("{id}.ui.run")
                        },
                        {
                            "id": format!("{id}.wipe"),
                            "kind": "button",
                            "label": { "source": "literal", "value": { "type": "text", "value": "Wipe" } },
                            "action": format!("{id}.ui.wipe")
                        }
                    ]
                }
            },
            "state": {
                "values": {
                    "name": { "type": "text", "value": "" },
                    "jobs": {
                        "type": "items",
                        "value": [
                            { "key": "job-1", "values": { "title": { "type": "text", "value": "nightly backup" } } }
                        ]
                    }
                }
            }
        }]
    })
}
