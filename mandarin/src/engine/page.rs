use argus_dom::Document;

pub struct Page {
    pub url: String,
    pub document: Document,
}

impl Page {
    pub fn from_html(url: impl Into<String>, html: &str) -> Self {
        let document = argus_html::parse(html);

        Self {
            url: url.into(),
            document,
        }
    }

    pub fn new_tab() -> Self {
        Self::from_html("mandarin://newtab", super::NEW_TAB)
    }
}
