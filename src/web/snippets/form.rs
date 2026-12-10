//! Server-side form decoding and validation for snippets.
//!
//! Native HTML validation is a convenience only: every submitted field is
//! checked again here, invalid input re-renders `422` with the entered values
//! and per-field messages, and nothing is written until the whole form passes.

use crate::{
    models::Snippet,
    web::{dates, icons},
};
use jiff::Timestamp;
use serde::Deserialize;
use topcoat::{
    context::Cx,
    view::{ViewExt, class, view},
};
use url::Url;

use super::styles;

/// The browser encoding of the create/edit form. Only field names and the
/// decoding side live here; the [SnippetForm] component renders the controls.
#[derive(Debug, Default, Deserialize)]
pub struct SnippetFormValues {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub shared_by: String,
    #[serde(default)]
    pub href: String,
    #[serde(default)]
    pub shared_on: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    /// Unchecked checkboxes are omitted by browsers, so absence means false.
    #[serde(default)]
    pub hidden: Option<String>,
}

impl SnippetFormValues {
    pub fn from_snippet(snippet: &Snippet) -> Self {
        Self {
            title: snippet.title.clone(),
            shared_by: snippet.shared_by.clone(),
            href: snippet.href.clone(),
            shared_on: dates::form_value(snippet.shared_on),
            summary: snippet.summary.clone(),
            description: snippet.description.clone(),
            icon: snippet.icon.clone(),
            hidden: snippet.hidden.then(|| "on".to_owned()),
        }
    }

    /// The values of a blank create form: hidden by default, Safari icon.
    pub fn blank() -> Self {
        Self {
            title: String::new(),
            shared_by: String::new(),
            href: String::new(),
            shared_on: crate::web::dates::today(),
            summary: String::new(),
            description: String::new(),
            icon: icons::DEFAULT.to_owned(),
            hidden: Some("on".to_owned()),
        }
    }

    pub fn is_checked(&self) -> bool {
        self.hidden.as_deref() == Some("on")
    }
}

/// One safe, field-level message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    pub field: &'static str,
    pub message: String,
}

/// A validated form, ready for the model layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedSnippet {
    pub taxonomy: String,
    pub hidden: bool,
    pub title: String,
    pub icon: String,
    pub shared_by: String,
    pub shared_on: Timestamp,
    pub summary: String,
    pub description: String,
    pub href: String,
}

/// The fields shared by the HTML form and the compatibility API. Both call
/// this so a value accepted by one surface is accepted by the other.
pub struct RawFields<'a> {
    pub taxonomy: &'a str,
    pub title: &'a str,
    pub shared_by: &'a str,
    pub summary: &'a str,
    pub href: &'a str,
    pub icon: &'a str,
}

/// Checks everything except the timestamp, returning the normalized values.
///
/// Kept private: the HTML form and the compatibility API both go through
/// [`validate`] and [`crate::web::api::snippets::validate_fields`], so the two
/// surfaces share one rule set.
pub fn validate_text_fields(
    fields: RawFields<'_>,
) -> Result<(String, String, String, String, String), Vec<FieldError>> {
    let mut errors = Vec::new();
    let title = fields.title.trim().to_owned();
    let shared_by = fields.shared_by.trim().to_owned();
    let summary = fields.summary.trim().to_owned();
    let icon = fields.icon.trim().to_owned();

    if title.is_empty() {
        errors.push(FieldError {
            field: "title",
            message: "A title is required.".into(),
        });
    }
    if shared_by.is_empty() {
        errors.push(FieldError {
            field: "shared_by",
            message: "Tell us who shared this.".into(),
        });
    }
    let href = match safe_absolute_url(fields.href) {
        Some(href) => href,
        None => {
            errors.push(FieldError {
                field: "href",
                message: "Enter a full http:// or https:// address.".into(),
            });
            String::new()
        }
    };
    if summary.is_empty() {
        errors.push(FieldError {
            field: "summary",
            message: "A one- or two-sentence summary is required.".into(),
        });
    }
    if icons::lookup(&icon).is_none() {
        errors.push(FieldError {
            field: "icon",
            message: "Choose one of the listed icons.".into(),
        });
    }
    if fields.taxonomy.trim().is_empty() {
        errors.push(FieldError {
            field: "taxonomy",
            message: "The URL is missing a taxonomy.".into(),
        });
    }

    if errors.is_empty() {
        Ok((title, shared_by, summary, href, icon))
    } else {
        Err(errors)
    }
}

/// Validates every field. Returns all field errors at once so the re-rendered
/// form can mark each one.
pub fn validate(
    taxonomy: &str,
    values: &SnippetFormValues,
) -> Result<ValidatedSnippet, Vec<FieldError>> {
    let (title, shared_by, summary, href, icon) = validate_text_fields(RawFields {
        taxonomy,
        title: &values.title,
        shared_by: &values.shared_by,
        summary: &values.summary,
        href: &values.href,
        icon: &values.icon,
    })?;

    let shared_on = match dates::parse_date(&values.shared_on) {
        Some(date) => dates::to_timestamp(date),
        None => {
            return Err(vec![FieldError {
                field: "shared_on",
                message: "Enter the date as YYYY-MM-DD.".into(),
            }]);
        }
    };

    Ok(ValidatedSnippet {
        taxonomy: taxonomy.trim().to_owned(),
        hidden: values.is_checked(),
        title,
        icon,
        shared_by,
        shared_on,
        summary,
        description: values.description.trim().to_owned(),
        href,
    })
}

/// Accepts only absolute `http`/`https` URLs, so no stored value can become an
/// executable or scheme-relative link.
pub fn safe_absolute_url(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let url = Url::parse(trimmed).ok()?;
    match url.scheme() {
        "http" | "https" => Some(url.into()),
        _ => None,
    }
}

/// The rendered admin form.
pub struct SnippetForm {
    pub heading: String,
    pub taxonomy: String,
    pub values: SnippetFormValues,
    pub errors: Vec<FieldError>,
    /// Where the form posts back to.
    pub action: String,
    pub submit_label: String,
    /// Shown above the form after a successful save redirected back here.
    pub saved: bool,
}

impl SnippetForm {
    fn error(&self, field: &str) -> Option<String> {
        self.errors
            .iter()
            .find(|error| error.field == field)
            .map(|error| error.message.clone())
    }
}

pub fn render<'a>(cx: &'a Cx, form: &'a SnippetForm) -> topcoat::view::BoxView<'a> {
    let title = form.error("title");
    let shared_by = form.error("shared_by");
    let href = form.error("href");
    let shared_on = form.error("shared_on");
    let summary = form.error("summary");
    let description = form.error("description");
    let icon = form.error("icon");
    let values = &form.values;
    let taxonomy = &form.taxonomy;
    let saved = form.saved;
    let action = &form.action;
    let heading = &form.heading;
    let submit_label = &form.submit_label;
    view! {
        <div class="mx-auto max-w-2xl">
            if saved {
                <p
                    class="mb-4 rounded border border-success bg-success-soft px-3 py-2"
                    role="status"
                >
                    "Saved."
                </p>
            }
            <h1 class=(styles::H1)>(heading)</h1>
            <form method="post" action=(action) class="space-y-4" novalidate="">
                <input type="hidden" name="taxonomy" value=(taxonomy)>
                <div>
                    <label class=(styles::LABEL) for="title">"Title"</label>
                    <input
                        id="title"
                        name="title"
                        type="text"
                        required=""
                        value=(&values.title)
                        class=(class!(styles::FIELD, styles::FIELD_INVALID if title.is_some()))
                        aria-invalid=(title.is_some().then_some("true"))
                        aria-describedby="title-help title-error"
                    >
                    <p id="title-help" class=(styles::HELP)>
                        "The title of the link - the blue part that you click on."
                    </p>
                    if let Some(message) = title {
                        <p id="title-error" class=(styles::ERROR_TEXT)>(message)</p>
                    }
                </div>
                <div>
                    <label class=(styles::LABEL) for="shared_by">"Shared by"</label>
                    <input
                        id="shared_by"
                        name="shared_by"
                        type="text"
                        required=""
                        value=(&values.shared_by)
                        class=(class!(
                            styles::FIELD,
                            styles::FIELD_INVALID if shared_by.is_some(),
                        ))
                        aria-invalid=(shared_by.is_some().then_some("true"))
                        aria-describedby="shared-by-help shared-by-error"
                    >
                    <p id="shared-by-help" class=(styles::HELP)>
                        "Who shared this with the community? Prefer Discord names to real names."
                    </p>
                    if let Some(message) = shared_by {
                        <p id="shared-by-error" class=(styles::ERROR_TEXT)>(message)</p>
                    }
                </div>
                <div>
                    <label class=(styles::LABEL) for="href">"URL"</label>
                    <input
                        id="href"
                        name="href"
                        type="url"
                        required=""
                        value=(&values.href)
                        class=(class!(styles::FIELD, styles::FIELD_INVALID if href.is_some()))
                        aria-invalid=(href.is_some().then_some("true"))
                        aria-describedby="href-help href-error"
                    >
                    <p id="href-help" class=(styles::HELP)>
                        "The URL to whatever interesting thing this snippet is about."
                    </p>
                    if let Some(message) = href {
                        <p id="href-error" class=(styles::ERROR_TEXT)>(message)</p>
                    }
                </div>
                <div>
                    <label class=(styles::LABEL) for="shared_on">"Shared on"</label>
                    <input
                        id="shared_on"
                        name="shared_on"
                        type="date"
                        required=""
                        value=(&values.shared_on)
                        class=(class!(
                            styles::FIELD,
                            styles::FIELD_INVALID if shared_on.is_some(),
                        ))
                        aria-invalid=(shared_on.is_some().then_some("true"))
                        aria-describedby="shared-on-help shared-on-error"
                    >
                    <p id="shared-on-help" class=(styles::HELP)>
                        "When was this shared? Dates are stored at midnight UTC."
                    </p>
                    if let Some(message) = shared_on {
                        <p id="shared-on-error" class=(styles::ERROR_TEXT)>(message)</p>
                    }
                </div>
                <div>
                    <label class=(styles::LABEL) for="icon">"Icon"</label>
                    <select
                        id="icon"
                        name="icon"
                        class=(class!(styles::FIELD, styles::FIELD_INVALID if icon.is_some()))
                        aria-invalid=(icon.is_some().then_some("true"))
                        aria-describedby="icon-help icon-error"
                    >
                        for choice in icons::ICONS {
                            <option
                                value=(choice.filename)
                                selected=(choice.filename == values.icon)
                            >
                                (choice.label)
                            </option>
                        }
                    </select>
                    <p id="icon-help" class=(styles::HELP)>
                        "Pick the icon used for this link. Adding icons requires a code change "
                        "to the website, see "
                        <a
                            class=(styles::LINK)
                            href="https://github.com/idevgames/idevgames.com/blob/mainline/src/web/icons.rs"
                        >
                            <code>"icons.rs"</code>
                        </a>
                        "."
                    </p>
                    if let Some(message) = icon {
                        <p id="icon-error" class=(styles::ERROR_TEXT)>(message)</p>
                    }
                </div>
                <div>
                    <label class=(styles::LABEL) for="summary">"Summary"</label>
                    <textarea
                        id="summary"
                        name="summary"
                        rows="3"
                        required=""
                        class=(class!(styles::FIELD, styles::FIELD_INVALID if summary.is_some()))
                        aria-invalid=(summary.is_some().then_some("true"))
                        aria-describedby="summary-help summary-error"
                    >
                        (&values.summary)
                    </textarea>
                    <p id="summary-help" class=(styles::HELP)>
                        "Describe this snippet in about a sentence, maybe two."
                    </p>
                    if let Some(message) = summary {
                        <p id="summary-error" class=(styles::ERROR_TEXT)>(message)</p>
                    }
                </div>
                <div>
                    <label class=(styles::LABEL) for="description">"Description"</label>
                    <textarea
                        id="description"
                        name="description"
                        rows="5"
                        class=(class!(
                            styles::FIELD,
                            styles::FIELD_INVALID if description.is_some(),
                        ))
                        aria-invalid=(description.is_some().then_some("true"))
                        aria-describedby="description-help description-error"
                    >
                        (&values.description)
                    </textarea>
                    <p id="description-help" class=(styles::HELP)>
                        "Describe this snippet, in about a paragraph. This isn't used on the "
                        "site currently, so leaving it blank is a-ok."
                    </p>
                    if let Some(message) = description {
                        <p id="description-error" class=(styles::ERROR_TEXT)>
                            (message)
                        </p>
                    }
                </div>
                <div class="flex items-center gap-2">
                    <input
                        id="hidden"
                        name="hidden"
                        type="checkbox"
                        checked=(values.is_checked())
                        class="h-4 w-4"
                    >
                    <label for="hidden">"Hidden"</label>
                </div>
                <div class="flex gap-2">
                    <button type="submit" class=(styles::BUTTON)>(submit_label)</button>
                    <a class=(styles::BUTTON_SECONDARY) href="/">"Cancel"</a>
                </div>
            </form>
        </div>
    }
    .boxed()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> SnippetFormValues {
        SnippetFormValues {
            title: "A title".into(),
            shared_by: "Someone".into(),
            href: "https://example.com/a".into(),
            shared_on: "2024-01-23".into(),
            summary: "A summary".into(),
            description: String::new(),
            icon: "safari.png".into(),
            hidden: None,
        }
    }

    #[test]
    fn valid_forms_produce_midnight_utc_timestamps() {
        let validated = validate("links", &valid()).unwrap();
        assert_eq!(validated.shared_on.to_string(), "2024-01-23T00:00:00Z");
        assert!(!validated.hidden, "an unchecked checkbox means visible");
        assert_eq!(validated.taxonomy, "links");
    }

    #[test]
    fn unsafe_urls_are_rejected() {
        for href in [
            "javascript:alert(1)",
            "data:text/html,x",
            "//evil.example.com",
            "not a url",
            "ftp://example.com/file",
        ] {
            let mut values = valid();
            values.href = href.into();
            let errors = validate("links", &values).unwrap_err();
            assert!(
                errors.iter().any(|error| error.field == "href"),
                "{href} should be rejected"
            );
        }
    }

    #[test]
    fn every_invalid_field_is_reported() {
        // Text fields are collected together; the date is reported once the
        // text fields pass, so both passes cover the whole form.
        let values = SnippetFormValues::default();
        let errors = validate("", &values).unwrap_err();
        let fields: Vec<_> = errors.iter().map(|error| error.field).collect();
        for expected in ["title", "shared_by", "href", "summary", "icon", "taxonomy"] {
            assert!(fields.contains(&expected), "missing {expected}");
        }

        let mut values = valid();
        values.shared_on.clear();
        let errors = validate("links", &values).unwrap_err();
        assert!(errors.iter().any(|error| error.field == "shared_on"));
    }

    #[test]
    fn unknown_icons_are_rejected() {
        let mut values = valid();
        values.icon = "evil.svg".into();
        assert!(
            validate("links", &values)
                .unwrap_err()
                .iter()
                .any(|error| error.field == "icon")
        );
    }
}
