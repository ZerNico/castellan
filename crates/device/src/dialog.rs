//! Messages an app shows with Android's own dialogs. Android tells their text.

use std::fmt;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dialog {
    pub title: String,
    pub message: String,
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
        let text = |id: &str| {
            let id = format!("resource-id=\"android:id/{id}\"");
            let node = xml
                .split("<node ")
                .find(|node| node.contains(&id) && node.contains(&package))?;
            let (_, text) = node.split_once("text=\"")?;
            let (text, _) = text.split_once('"')?;
            Some(plain(text)).filter(|text| !text.is_empty())
        };
        let (title, message) = (text("alertTitle"), text("message"));
        if title.is_none() && message.is_none() {
            return None;
        }
        Some(Self {
            title: title.unwrap_or_default(),
            message: message.unwrap_or_default(),
        })
    }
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
                 class=\"android.widget.TextView\" package=\"a.b\" /></node>"
            )
        };
        let xml = [
            node("", "Back"),
            node("android:id/alertTitle", "Anyone there?"),
            node("android:id/message", "You &amp; the &quot;village&quot;"),
        ]
        .concat();
        let dialog = Dialog::read(&xml, "a.b").unwrap();
        assert_eq!(dialog.to_string(), "Anyone there?: You & the \"village\"");
        // Another app's doesn't count, and neither does a screen without one.
        assert_eq!(Dialog::read(&xml, "c.d"), None);
        assert_eq!(Dialog::read(&node("", "Back"), "a.b"), None);
    }
}
