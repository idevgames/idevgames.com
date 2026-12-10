//! Branded error pages.
//!
//! Handlers signal 400/401/403/404/500 through Topcoat's router errors; this
//! module turns them into a complete page inside the normal layout, keeping the
//! status code the error chose. Anything unrecognized stays a 500.

use topcoat::{
    Error, Result,
    context::Cx,
    router::{
        StatusCode,
        error::{
            BadRequestError, ForbiddenError, InternalServerError, NotFoundError, UnauthorizedError,
        },
    },
    view::{View, view},
};

/// Builds the fallback view for an error raised while rendering a page.
///
/// This runs inside an [`error_boundary`], whose fallback is synchronous, so it
/// renders only what the error already says.
pub fn fallback(cx: &Cx, error: Error) -> Result<impl View> {
    if !is_page_error(&error) {
        // Redirects, rewrites, and timeouts keep their own responses; only the
        // page-level statuses are rendered as branded pages.
        return Err(error);
    }
    let (status, heading, detail) = describe(&error);
    let _ = cx;
    Ok(view! {
        (status)
        <section class="mx-auto max-w-prose space-y-4 py-6 text-center">
            <h1 class="text-2xl font-semibold">(heading)</h1>
            <p>(detail)</p>
            if status == StatusCode::UNAUTHORIZED {
                <p>
                    <a class="underline" href="/login">"Log in with GitHub"</a>
                    " to continue."
                </p>
            }
            <p>
                <a class="underline" href="/">"Return to the homepage"</a>
                " or browse "
                <a class="underline" href="/snippets/links/page/0">"the links"</a>
                "."
            </p>
        </section>
    })
}

/// Whether the error is one the branded page renders itself.
pub fn is_page_error(error: &Error) -> bool {
    error.downcast_ref::<NotFoundError>().is_some()
        || error.downcast_ref::<UnauthorizedError>().is_some()
        || error.downcast_ref::<ForbiddenError>().is_some()
        || error.downcast_ref::<BadRequestError>().is_some()
        || error.downcast_ref::<InternalServerError>().is_some()
}

/// Maps known router errors onto the visible page.
pub fn describe(error: &Error) -> (StatusCode, &'static str, String) {
    if let Some(not_found) = error.downcast_ref::<NotFoundError>() {
        let _ = not_found;
        (
            StatusCode::NOT_FOUND,
            "Page not found",
            "This address does not exist, or the thing you wanted is hidden from you.".to_owned(),
        )
    } else if error.downcast_ref::<UnauthorizedError>().is_some() {
        (
            StatusCode::UNAUTHORIZED,
            "Sign in required",
            "Only editors may open this page. Log in with GitHub and try again.".to_owned(),
        )
    } else if error.downcast_ref::<ForbiddenError>().is_some() {
        (
            StatusCode::FORBIDDEN,
            "Not authorized",
            "Your account is signed in but it is not allowed to do that.".to_owned(),
        )
    } else if let Some(bad_request) = error.downcast_ref::<BadRequestError>() {
        (
            StatusCode::BAD_REQUEST,
            "Bad request",
            bad_request.description().to_owned(),
        )
    } else {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Something went wrong",
            "The server ran into a problem handling that request. It has been logged.".to_owned(),
        )
    }
}
