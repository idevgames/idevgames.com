//! Presentation constants shared by the pages.
//!
//! Tailwind class names stay whole literals in Rust, and views combine them
//! with `class!`; nothing here assembles a utility name at runtime.

pub const H1: &str = "mb-4 text-2xl font-semibold";

pub const H2: &str = "mb-2 text-xl font-semibold";

pub const MUTED: &str = "text-sm text-muted";

pub const FIELD: &str = "w-full rounded border border-border bg-white px-3 py-2 text-panel-foreground focus:border-accent focus:outline-none focus:ring-2 focus:ring-accent";

pub const FIELD_INVALID: &str = "border-error focus:border-error focus:ring-error";

pub const LABEL: &str = "mb-1 block font-medium";

pub const HELP: &str = "mt-1 text-sm text-muted";

pub const ERROR_TEXT: &str = "mt-1 text-sm text-error";

pub const BUTTON: &str = "inline-flex items-center rounded bg-accent px-4 py-2 font-medium text-white hover:bg-accent-strong focus:outline-none focus:ring-2 focus:ring-accent focus:ring-offset-2";

pub const BUTTON_SECONDARY: &str = "inline-flex items-center rounded border border-border bg-white px-4 py-2 font-medium text-panel-foreground hover:bg-surface focus:outline-none focus:ring-2 focus:ring-accent focus:ring-offset-2";

pub const LINK: &str = "text-accent underline hover:text-accent-strong";

pub const LIST_ITEM: &str = "flex items-start gap-2 border-b border-border py-2 last:border-b-0";

pub const ICON: &str = "mt-0.5 h-6 w-6 shrink-0 object-contain";

/// A pager entry that can be followed.
pub const PAGER_LINK: &str = "rounded border border-border px-3 py-1 hover:bg-surface focus:outline-none focus:ring-2 focus:ring-accent";

/// The pager entry for the page being shown: present, but not a link.
pub const PAGER_CURRENT: &str = "rounded border border-accent bg-accent px-3 py-1 text-white";

/// A pager boundary that cannot be followed: present, but not a link.
pub const PAGER_DISABLED: &str = "rounded border border-border px-3 py-1 text-muted";
