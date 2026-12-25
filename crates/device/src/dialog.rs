//! Messages an app shows with Android's own dialogs. Android tells their text.

use std::fmt;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dialog {
    pub title: String,
    pub message: String,
    /// What they say and where their middles are, in pixels.
    pub buttons: Vec<(String, (f64, f64))>,
}

impl fmt::Display for Dialog {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}", self.title, self.message)
    }
}

impl Dialog {
    /// From Android's description of everything on the screen.
    pub(crate) fn read(xml: &str, app: &str) -> Option<Self> {
        let package = format!("package=\"{app}\"");
        let node = |id: &str| {
            let id = format!("resource-id=\"android:id/{id}\"");
            let mut nodes = xml.split("<node ");
            nodes.find(|node| node.contains(&id) && node.contains(&package))
        };
        let text = |id: &str| {
            let text = plain(attribute(node(id)?, "text")?);
            Some(text).filter(|text| !text.is_empty())
        };
        let button = |id: &&str| Some((text(id)?, middle(attribute(node(id)?, "bounds")?)?));
        let (title, message) = (text("alertTitle"), text("message"));
        if title.is_none() && message.is_none() {
            return None;
        }
        Some(Self {
            title: title.unwrap_or_default(),
            message: message.unwrap_or_default(),
            buttons: ["button1", "button2", "button3"]
                .iter()
                .filter_map(button)
                .collect(),
        })
    }

    /// Android's own message that an app doesn't respond or stopped, whichever it is. It stays in
    /// front of everything, also after the app was started again. Its buttons are called "Wait"
    /// and "Close" here, in any language.
    pub(crate) fn of_system(xml: &str) -> Option<Self> {
        let node = |id: &str| {
            let id = format!("resource-id=\"android:id/{id}\"");
            xml.split("<node ").find(|node| node.contains(&id))
        };
        let known = [("aerr_wait", "Wait"), ("aerr_close", "Close")];
        let button = |(id, says): (&str, &str)| {
            Some((says.to_string(), middle(attribute(node(id)?, "bounds")?)?))
        };
        let buttons: Vec<_> = known.into_iter().filter_map(button).collect();
        let title = node("alertTitle").and_then(|node| attribute(node, "text"));
        (!buttons.is_empty()).then(|| Self {
            title: title.map_or_else(|| "An app doesn't respond".into(), plain),
            message: String::new(),
            buttons,
        })
    }

    /// Where a button is that says this.
    pub fn button(&self, text: &str) -> Option<(f64, f64)> {
        let mut buttons = self.buttons.iter();
        let found = buttons.find(|(says, _)| says.eq_ignore_ascii_case(text))?;
        Some(found.1)
    }
}

/// Where a text is on the screen that says just one of these, the first one if there are several.
pub(crate) fn find(xml: &str, texts: &[&str]) -> Option<(f64, f64)> {
    let says = |node: &str, name: &str| {
        let text = attribute(node, name).map(plain).unwrap_or_default();
        texts
            .iter()
            .any(|one| text.to_lowercase() == one.to_lowercase())
    };
    let mut nodes = xml.split("<node ");
    let node = nodes.find(|node| says(node, "text") || says(node, "content-desc"))?;
    middle(attribute(node, "bounds")?)
}

fn attribute<'a>(node: &'a str, name: &str) -> Option<&'a str> {
    let (_, value) = node.split_once(&format!(" {name}=\""))?;
    Some(value.split_once('"')?.0)
}

/// Of an area like `[10,20][30,40]`.
fn middle(bounds: &str) -> Option<(f64, f64)> {
    let numbers = bounds
        .split(['[', ']', ','])
        .filter(|part| !part.is_empty());
    let numbers: Result<Vec<f64>, _> = numbers.map(str::parse).collect();
    let [left, top, right, bottom] = numbers.ok()?[..] else {
        return None;
    };
    Some(((left + right) / 2.0, (top + bottom) / 2.0))
}

fn plain(text: &str) -> String {
    [
        ("&#10;", " "),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&#39;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.into(), |text: String, (from, to)| {
        text.replace(from, to)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_apps_dialog() {
        let node = |id: &str, text: &str| {
            format!(
                "<node index=\"0\" text=\"{text}\" resource-id=\"{id}\" \
                 class=\"android.widget.TextView\" package=\"a.b\" bounds=\"[10,20][30,60]\" /></node>"
            )
        };
        let xml = [
            node("", "Back"),
            node("android:id/alertTitle", "Anyone there?"),
            node("android:id/message", "You &amp; the &quot;village&quot;"),
            node("android:id/button2", "Never"),
        ]
        .concat();
        let dialog = Dialog::read(&xml, "a.b").unwrap();
        assert_eq!(dialog.to_string(), "Anyone there?: You & the \"village\"");
        assert_eq!(dialog.button("NEVER"), Some((20.0, 40.0)));
        assert_eq!(dialog.button("Later"), None);
        // Another app's doesn't count, and neither does a screen without one.
        assert_eq!(Dialog::read(&xml, "c.d"), None);
        assert_eq!(Dialog::read(&node("", "Back"), "a.b"), None);
        assert_eq!(Dialog::of_system(&xml), None);
    }

    #[test]
    fn finds_a_text_in_any_language() {
        let xml = "<node text=\"Updates\" bounds=\"[0,0][9,9]\" />\
                   <node text=\"\" content-desc=\"METTRE \u{c0} JOUR\" bounds=\"[10,20][30,40]\" />";
        let texts = ["Update", "Mettre \u{e0} jour"];
        assert_eq!(find(xml, &texts), Some((20.0, 30.0)));
        assert_eq!(find(xml, &["Update"]), None);
    }

    #[test]
    fn reads_that_an_app_doesnt_respond() {
        let xml = "<node text=\"Close app\" resource-id=\"android:id/aerr_close\" \
                   package=\"android\" bounds=\"[312,327][967,399]\" />\
                   <node text=\"Warten\" resource-id=\"android:id/aerr_wait\" \
                   package=\"android\" bounds=\"[312,399][967,471]\" />";
        let dialog = Dialog::of_system(xml).unwrap();
        assert_eq!(dialog.button("Wait"), Some((639.5, 435.0)));
        assert_eq!(dialog.button("Close"), Some((639.5, 363.0)));
    }
}
